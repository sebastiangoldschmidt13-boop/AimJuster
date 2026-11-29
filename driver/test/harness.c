/* SPDX-License-Identifier: MIT */
/*
 * User-mode test harness for ajdrv.c: the REAL driver code, compiled against small fakes of the
 * kernel functions it imports. Exercises DriverEntry (boot profile from the registry), AddDevice,
 * the mouse CONNECT hook, the packet callback, the admin-only control device, IOCTL set/get and
 * validation, PnP removal and unload. Run by driver\build.ps1.
 *
 * Copyright (c) 2026 FrDevSpeefe. MIT License.
 */
#include <ntifs.h>
#include <ntddk.h>
#include <kbdmou.h>
#include <ntddmou.h>
#include "../src/aj_transform.h"

int __cdecl printf(const char *, ...);
void *__cdecl calloc(size_t, size_t);

#define IOCTL_AJ_SET_PROFILE CTL_CODE(FILE_DEVICE_UNKNOWN, 0x800, METHOD_BUFFERED, FILE_WRITE_ACCESS)
#define IOCTL_AJ_GET_PROFILE CTL_CODE(FILE_DEVICE_UNKNOWN, 0x801, METHOD_BUFFERED, FILE_READ_ACCESS)

NTSTATUS DriverEntry(PDRIVER_OBJECT DriverObject, PUNICODE_STRING RegistryPath);

/* ------------------------------------------------------------------ fake kernel state */
static int g_fail = 0, g_checks = 0;
#define CHECK(cond, what) do { g_checks++; if (!(cond)) { g_fail++; printf("FAIL: %s (line %d)\n", what, __LINE__); } } while (0)

static PDEVICE_OBJECT g_created[8];
static int g_ncreated = 0, g_deleted = 0, g_links = 0, g_detached = 0, g_calls = 0, g_completed = 0;
static PDEVICE_OBJECT g_last_call_target = NULL;
static NTSTATUS g_last_complete_status = 0;
static BOOLEAN g_is_admin = TRUE;
static AJ_PROFILE g_reg_profile;
static int g_reg_has_profile = 0;
static DEVICE_OBJECT g_lower, g_pdo, g_class;

NTSTATUS NTAPI IoCreateDevice(PDRIVER_OBJECT DriverObject, ULONG DeviceExtensionSize, PUNICODE_STRING DeviceName, DEVICE_TYPE DeviceType, ULONG DeviceCharacteristics, BOOLEAN Exclusive, PDEVICE_OBJECT *DeviceObject)
{
    PDEVICE_OBJECT d = (PDEVICE_OBJECT)calloc(1, sizeof(DEVICE_OBJECT));
    d->DeviceExtension = calloc(1, DeviceExtensionSize);
    d->DriverObject = DriverObject;
    d->DeviceType = DeviceType;
    d->Flags = DO_DEVICE_INITIALIZING;
    g_created[g_ncreated++] = d;
    *DeviceObject = d;
    return STATUS_SUCCESS;
}
VOID NTAPI IoDeleteDevice(PDEVICE_OBJECT DeviceObject) { g_deleted++; }
NTSTATUS NTAPI IoCreateSymbolicLink(PUNICODE_STRING SymbolicLinkName, PUNICODE_STRING DeviceName) { g_links++; return STATUS_SUCCESS; }
NTSTATUS NTAPI IoDeleteSymbolicLink(PUNICODE_STRING SymbolicLinkName) { g_links--; return STATUS_SUCCESS; }
PDEVICE_OBJECT NTAPI IoAttachDeviceToDeviceStack(PDEVICE_OBJECT SourceDevice, PDEVICE_OBJECT TargetDevice) { return &g_lower; }
VOID NTAPI IoDetachDevice(PDEVICE_OBJECT TargetDevice) { g_detached++; }
NTSTATUS FASTCALL IofCallDriver(PDEVICE_OBJECT DeviceObject, PIRP Irp) { g_calls++; g_last_call_target = DeviceObject; return STATUS_SUCCESS; }
VOID FASTCALL IofCompleteRequest(PIRP Irp, CCHAR PriorityBoost) { g_completed++; g_last_complete_status = Irp->IoStatus.Status; }
NTSTATUS NTAPI PoCallDriver(PDEVICE_OBJECT DeviceObject, PIRP Irp) { g_calls++; g_last_call_target = DeviceObject; return STATUS_SUCCESS; }
VOID NTAPI PoStartNextPowerIrp(PIRP Irp) {}
KIRQL NTAPI KeAcquireSpinLockRaiseToDpc(PKSPIN_LOCK SpinLock) { return 0; }
VOID NTAPI KeReleaseSpinLock(PKSPIN_LOCK SpinLock, KIRQL NewIrql) {}
VOID NTAPI KeAcquireSpinLockAtDpcLevel(PKSPIN_LOCK SpinLock) {}
VOID NTAPI KeReleaseSpinLockFromDpcLevel(PKSPIN_LOCK SpinLock) {}
VOID NTAPI RtlInitUnicodeString(PUNICODE_STRING DestinationString, PCWSTR SourceString)
{
    USHORT n = 0;
    while (SourceString && SourceString[n]) n++;
    DestinationString->Buffer = (PWSTR)SourceString;
    DestinationString->Length = (USHORT)(n * 2);
    DestinationString->MaximumLength = (USHORT)(n * 2 + 2);
}
VOID NTAPI SeCaptureSubjectContext(PSECURITY_SUBJECT_CONTEXT SubjectContext) {}
VOID NTAPI SeLockSubjectContext(PSECURITY_SUBJECT_CONTEXT SubjectContext) {}
VOID NTAPI SeUnlockSubjectContext(PSECURITY_SUBJECT_CONTEXT SubjectContext) {}
VOID NTAPI SeReleaseSubjectContext(PSECURITY_SUBJECT_CONTEXT SubjectContext) {}
BOOLEAN NTAPI SeTokenIsAdmin(PACCESS_TOKEN Token) { return g_is_admin; }
static LONGLONG g_qpc = 1000000; /* fake 10 MHz performance counter */
LARGE_INTEGER NTAPI KeQueryPerformanceCounter(PLARGE_INTEGER PerformanceFrequency)
{
    LARGE_INTEGER v;
    if (PerformanceFrequency) PerformanceFrequency->QuadPart = 10000000;
    v.QuadPart = g_qpc;
    return v;
}
NTSTATUS NTAPI ZwOpenKey(PHANDLE KeyHandle, ACCESS_MASK DesiredAccess, POBJECT_ATTRIBUTES ObjectAttributes) { *KeyHandle = (HANDLE)1; return STATUS_SUCCESS; }
NTSTATUS NTAPI ZwClose(HANDLE Handle) { return STATUS_SUCCESS; }
NTSTATUS NTAPI ZwQueryValueKey(HANDLE KeyHandle, PUNICODE_STRING ValueName, KEY_VALUE_INFORMATION_CLASS KeyValueInformationClass, PVOID KeyValueInformation, ULONG Length, PULONG ResultLength)
{
    PKEY_VALUE_PARTIAL_INFORMATION info = (PKEY_VALUE_PARTIAL_INFORMATION)KeyValueInformation;
    if (!g_reg_has_profile) return STATUS_OBJECT_NAME_NOT_FOUND;
    info->Type = REG_BINARY;
    info->DataLength = sizeof(AJ_PROFILE);
    RtlCopyMemory(info->Data, &g_reg_profile, sizeof(AJ_PROFILE));
    *ResultLength = sizeof(KEY_VALUE_PARTIAL_INFORMATION) + sizeof(AJ_PROFILE);
    return STATUS_SUCCESS;
}

/* ------------------------------------------------------------------ helpers */
typedef struct { IRP irp; IO_STACK_LOCATION stack[2]; } FAKE_IRP;

static PIRP make_irp(FAKE_IRP *f, UCHAR major, ULONG code, PVOID buffer, ULONG in_len, ULONG out_len)
{
    RtlZeroMemory(f, sizeof(*f));
    f->irp.StackCount = 2;
    f->irp.CurrentLocation = 1;
    f->irp.Tail.Overlay.CurrentStackLocation = &f->stack[0];
    f->irp.AssociatedIrp.SystemBuffer = buffer;
    f->stack[0].MajorFunction = major;
    f->stack[0].Parameters.DeviceIoControl.IoControlCode = code;
    f->stack[0].Parameters.DeviceIoControl.InputBufferLength = in_len;
    f->stack[0].Parameters.DeviceIoControl.OutputBufferLength = out_len;
    f->stack[0].Parameters.DeviceIoControl.Type3InputBuffer = buffer;
    return &f->irp;
}

static MOUSE_INPUT_DATA g_seen[16];
static ULONG g_seen_n = 0;
static PDEVICE_OBJECT g_seen_dev = NULL;

static VOID STDAPICALLTYPE class_service(PVOID ctx, PVOID start, PVOID end, PVOID consumed)
{
    PMOUSE_INPUT_DATA s = (PMOUSE_INPUT_DATA)start, e = (PMOUSE_INPUT_DATA)end;
    g_seen_dev = (PDEVICE_OBJECT)ctx;
    g_seen_n = 0;
    while (s < e && g_seen_n < 16) g_seen[g_seen_n++] = *s++;
    *(PULONG)consumed = g_seen_n;
}

static AJ_PROFILE test_profile(void)
{
    AJ_PROFILE p;
    RtlZeroMemory(&p, sizeof(p));
    p.version = AJ_PROFILE_VERSION; p.enabled = 1; p.cos_q32 = 4285193460LL; p.sin_q32 = -149876941LL;
    p.x_pos_q16 = 60949; p.x_neg_q16 = 63387; p.y_pos_q16 = 57901; p.y_neg_q16 = 56164;
    return p;
}

int main(void)
{
    static DRIVER_OBJECT drv;
    static DRIVER_EXTENSION drvext;
    UNICODE_STRING regpath;
    PDEVICE_OBJECT control, filter;
    FAKE_IRP f;
    NTSTATUS st;
    AJ_PROFILE boot = test_profile(), got, bad;
    CONNECT_DATA connect;
    PSERVICE_CALLBACK_ROUTINE hooked;
    MOUSE_INPUT_DATA packets[3];
    ULONG consumed = 0;

    /* DriverEntry with a boot profile in the registry. */
    drv.DriverExtension = &drvext;
    g_reg_profile = boot;
    g_reg_has_profile = 1;
    RtlInitUnicodeString(&regpath, L"\\Registry\\Machine\\System\\CurrentControlSet\\Services\\ajdrv");
    st = DriverEntry(&drv, &regpath);
    CHECK(st == STATUS_SUCCESS, "DriverEntry succeeds");
    CHECK(g_ncreated == 1 && g_links == 1, "control device and symbolic link created");
    CHECK(drv.DriverExtension->AddDevice != NULL && drv.DriverUnload != NULL, "AddDevice and Unload set");
    control = g_created[0];
    CHECK(!(control->Flags & DO_DEVICE_INITIALIZING), "control device initialised");

    /* GET returns the boot profile (as admin). */
    RtlZeroMemory(&got, sizeof(got));
    drv.MajorFunction[IRP_MJ_CREATE](control, make_irp(&f, IRP_MJ_CREATE, 0, NULL, 0, 0));
    CHECK(g_last_complete_status == STATUS_SUCCESS, "admin can open the control device");
    drv.MajorFunction[IRP_MJ_DEVICE_CONTROL](control, make_irp(&f, IRP_MJ_DEVICE_CONTROL, IOCTL_AJ_GET_PROFILE, &got, 0, sizeof(got)));
    CHECK(g_last_complete_status == STATUS_SUCCESS && f.irp.IoStatus.Information == sizeof(AJ_PROFILE), "GET succeeds");
    CHECK(RtlCompareMemory(&got, &boot, sizeof(got)) == sizeof(got), "boot profile loaded from the registry");

    /* Non-admins can't open it. */
    g_is_admin = FALSE;
    drv.MajorFunction[IRP_MJ_CREATE](control, make_irp(&f, IRP_MJ_CREATE, 0, NULL, 0, 0));
    CHECK(g_last_complete_status == STATUS_ACCESS_DENIED, "non-admin open is denied");
    g_is_admin = TRUE;

    /* Invalid profiles are rejected; a neutral one is accepted. */
    bad = boot;
    bad.x_pos_q16 = 5;
    drv.MajorFunction[IRP_MJ_DEVICE_CONTROL](control, make_irp(&f, IRP_MJ_DEVICE_CONTROL, IOCTL_AJ_SET_PROFILE, &bad, sizeof(bad), 0));
    CHECK(g_last_complete_status == STATUS_INVALID_PARAMETER, "out-of-range profile rejected");
    drv.MajorFunction[IRP_MJ_DEVICE_CONTROL](control, make_irp(&f, IRP_MJ_DEVICE_CONTROL, IOCTL_AJ_SET_PROFILE, &bad, 3, 0));
    CHECK(g_last_complete_status == STATUS_INVALID_PARAMETER, "wrong-size profile rejected");

    /* AddDevice attaches above the port driver. */
    st = drv.DriverExtension->AddDevice(&drv, &g_pdo);
    CHECK(st == STATUS_SUCCESS && g_ncreated == 2, "AddDevice creates the filter device");
    filter = g_created[1];
    CHECK(!(filter->Flags & DO_DEVICE_INITIALIZING), "filter device initialised");

    /* mouclass connects: the filter must swap in its own callback and forward the request. */
    connect.ClassDeviceObject = &g_class;
    connect.ClassService = (PVOID)(ULONG_PTR)class_service;
    g_calls = 0;
    st = drv.MajorFunction[IRP_MJ_INTERNAL_DEVICE_CONTROL](filter, make_irp(&f, IRP_MJ_INTERNAL_DEVICE_CONTROL, IOCTL_INTERNAL_MOUSE_CONNECT, &connect, sizeof(connect), 0));
    CHECK(g_calls == 1 && g_last_call_target == &g_lower, "CONNECT forwarded to the port driver");
    CHECK(connect.ClassDeviceObject == filter && connect.ClassService != (PVOID)(ULONG_PTR)class_service, "CONNECT hooked");
    hooked = (PSERVICE_CALLBACK_ROUTINE)(ULONG_PTR)connect.ClassService;

    /* A second connect is refused. */
    drv.MajorFunction[IRP_MJ_INTERNAL_DEVICE_CONTROL](filter, make_irp(&f, IRP_MJ_INTERNAL_DEVICE_CONTROL, IOCTL_INTERNAL_MOUSE_CONNECT, &connect, sizeof(connect), 0));
    CHECK(g_last_complete_status == STATUS_SHARING_VIOLATION, "second CONNECT refused");

    /* Packets go through the profile and on to mouclass; absolute packets are untouched. */
    RtlZeroMemory(packets, sizeof(packets));
    packets[0].LastX = 37; packets[0].LastY = -12;
    packets[1].LastX = -250; packets[1].LastY = 90;
    packets[2].LastX = 30000; packets[2].LastY = 20000; packets[2].Flags = MOUSE_MOVE_ABSOLUTE;
    hooked(filter, &packets[0], &packets[3], &consumed);
    {
        long long rx = 0, ry = 0;
        long x0 = 37, y0 = -12, x1 = -250, y1 = 90;
        aj_transform(&boot, &rx, &ry, &x0, &y0, 65536);
        aj_transform(&boot, &rx, &ry, &x1, &y1, 65536);
        CHECK(g_seen_dev == &g_class && g_seen_n == 3 && consumed == 3, "all packets handed to mouclass");
        CHECK(g_seen[0].LastX == x0 && g_seen[0].LastY == y0, "packet 1 transformed exactly");
        CHECK(g_seen[1].LastX == x1 && g_seen[1].LastY == y1, "packet 2 transformed exactly (remainder carried)");
        CHECK(g_seen[2].LastX == 30000 && g_seen[2].LastY == 20000, "absolute packet untouched");
    }

    /* SET neutral: counts pass through unchanged. */
    {
        AJ_PROFILE neutral;
        RtlZeroMemory(&neutral, sizeof(neutral));
        neutral.version = AJ_PROFILE_VERSION;
        neutral.cos_q32 = 4294967296LL;
        neutral.x_pos_q16 = neutral.x_neg_q16 = neutral.y_pos_q16 = neutral.y_neg_q16 = 65536;
        drv.MajorFunction[IRP_MJ_DEVICE_CONTROL](control, make_irp(&f, IRP_MJ_DEVICE_CONTROL, IOCTL_AJ_SET_PROFILE, &neutral, sizeof(neutral), 0));
        CHECK(g_last_complete_status == STATUS_SUCCESS, "neutral profile accepted");
        RtlZeroMemory(packets, sizeof(packets));
        packets[0].LastX = 37; packets[0].LastY = -12;
        hooked(filter, &packets[0], &packets[1], &consumed);
        CHECK(g_seen[0].LastX == 37 && g_seen[0].LastY == -12, "neutral passes counts through bit-for-bit");
    }

    /* A profile with a speed curve: the gain must follow the time between batches. */
    {
        AJ_PROFILE c = test_profile();
        long long rx = 0, ry = 0;
        long ex = 20, ey = 0;
        c.curve_points = 3;
        c.curve_speed_q16[0] = 65536; c.curve_speed_q16[1] = 655360; c.curve_speed_q16[2] = 6553600;
        c.curve_gain_q16[0] = 49152; c.curve_gain_q16[1] = 65536; c.curve_gain_q16[2] = 98304;
        drv.MajorFunction[IRP_MJ_DEVICE_CONTROL](control, make_irp(&f, IRP_MJ_DEVICE_CONTROL, IOCTL_AJ_SET_PROFILE, &c, sizeof(c), 0));
        CHECK(g_last_complete_status == STATUS_SUCCESS, "profile with curve accepted");
        /* First batch primes the clock; the next one comes 1 ms later: 20 counts = 20 counts/ms. */
        RtlZeroMemory(packets, sizeof(packets));
        packets[0].LastX = 1;
        hooked(filter, &packets[0], &packets[1], &consumed);
        g_qpc += 10000;
        RtlZeroMemory(packets, sizeof(packets));
        packets[0].LastX = 20;
        hooked(filter, &packets[0], &packets[1], &consumed);
        aj_transform(&c, &rx, &ry, &ex, &ey, aj_curve_gain(&c, 20, 0, 65536));
        CHECK(aj_curve_gain(&c, 20, 0, 65536) > 65536, "a fast report gets more gain");
        CHECK(g_seen[0].LastX >= ex - 1 && g_seen[0].LastX <= ex + 1 && g_seen[0].LastY >= ey - 1 && g_seen[0].LastY <= ey + 1, "curve gain applied in the callback with the measured time");
        bad = c;
        bad.curve_speed_q16[2] = 1;
        drv.MajorFunction[IRP_MJ_DEVICE_CONTROL](control, make_irp(&f, IRP_MJ_DEVICE_CONTROL, IOCTL_AJ_SET_PROFILE, &bad, sizeof(bad), 0));
        CHECK(g_last_complete_status == STATUS_INVALID_PARAMETER, "curve with unordered speeds rejected");
    }

    /* Straight lines: a near-horizontal report comes out exactly horizontal, same length; a
     * diagonal one is untouched; an angle above 30 degrees is refused. */
    {
        AJ_PROFILE s;
        RtlZeroMemory(&s, sizeof(s));
        s.version = AJ_PROFILE_VERSION; s.enabled = 1; s.cos_q32 = 4294967296LL; s.sin_q32 = 0;
        s.x_pos_q16 = s.x_neg_q16 = s.y_pos_q16 = s.y_neg_q16 = 65536;
        s.snap_tan_q16 = 17560; /* 15 degrees */
        drv.MajorFunction[IRP_MJ_DEVICE_CONTROL](control, make_irp(&f, IRP_MJ_DEVICE_CONTROL, IOCTL_AJ_SET_PROFILE, &s, sizeof(s), 0));
        CHECK(g_last_complete_status == STATUS_SUCCESS, "profile with straight lines accepted");
        RtlZeroMemory(packets, sizeof(packets));
        packets[0].LastX = 40; packets[0].LastY = 3; /* 4.3 degrees off horizontal */
        hooked(filter, &packets[0], &packets[1], &consumed);
        CHECK(g_seen[0].LastY == 0 && g_seen[0].LastX == 40, "near-horizontal report snapped onto the axis, length kept");
        RtlZeroMemory(packets, sizeof(packets));
        packets[0].LastX = -2; packets[0].LastY = -30; /* near-vertical, moving up-left */
        hooked(filter, &packets[0], &packets[1], &consumed);
        CHECK(g_seen[0].LastX == 0 && g_seen[0].LastY == -30, "near-vertical report snapped onto the axis");
        RtlZeroMemory(packets, sizeof(packets));
        packets[0].LastX = 20; packets[0].LastY = 20;
        hooked(filter, &packets[0], &packets[1], &consumed);
        CHECK(g_seen[0].LastX == 20 && g_seen[0].LastY == 20, "diagonal report untouched");
        bad = s;
        bad.snap_tan_q16 = 65536; /* 45 degrees */
        drv.MajorFunction[IRP_MJ_DEVICE_CONTROL](control, make_irp(&f, IRP_MJ_DEVICE_CONTROL, IOCTL_AJ_SET_PROFILE, &bad, sizeof(bad), 0));
        CHECK(g_last_complete_status == STATUS_INVALID_PARAMETER, "straight lines above 30 degrees rejected");
    }

    /* Other requests to the filter pass straight down. */
    g_calls = 0;
    drv.MajorFunction[IRP_MJ_READ](filter, make_irp(&f, IRP_MJ_READ, 0, NULL, 0, 0));
    CHECK(g_calls == 1 && g_last_call_target == &g_lower, "other IRPs forwarded");
    g_calls = 0;
    drv.MajorFunction[IRP_MJ_POWER](filter, make_irp(&f, IRP_MJ_POWER, 0, NULL, 0, 0));
    CHECK(g_calls == 1, "power IRP forwarded");

    /* PnP removal detaches and deletes the filter. */
    make_irp(&f, IRP_MJ_PNP, 0, NULL, 0, 0);
    f.stack[0].MinorFunction = IRP_MN_REMOVE_DEVICE;
    drv.MajorFunction[IRP_MJ_PNP](filter, &f.irp);
    CHECK(g_detached == 1 && g_deleted == 1, "remove detaches and deletes the filter");

    /* Unload removes the control device and link. */
    drv.DriverUnload(&drv);
    CHECK(g_links == 0 && g_deleted == 2, "unload deletes the control device and link");

    printf("%s: %d checks, %d failed\n", g_fail ? "HARNESS FAIL" : "HARNESS PASS", g_checks, g_fail);
    return g_fail ? 1 : 0;
}
