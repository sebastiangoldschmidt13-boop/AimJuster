/* SPDX-License-Identifier: MIT */
/*
 * AimJuster Driver (ajdrv.sys) - a WDM upper filter for the mouse class.
 *
 * It sits below mouclass in every mouse stack (it is listed first in the mouse class
 * UpperFilters, the same place Raw Accel uses). When mouclass connects to the port driver with
 * IOCTL_INTERNAL_MOUSE_CONNECT, the filter swaps in its own service callback, transforms each
 * relative MOUSE_INPUT_DATA packet with the AimJuster profile, and hands the packets on to
 * mouclass. Everything above it - Raw Input, the cursor, every game - sees the corrected counts.
 * Nothing in user mode has to keep running.
 *
 * Control: \\.\AimJusterDriver, administrators only.
 *   IOCTL_AJ_SET_PROFILE  in:  AJ_PROFILE   (validated, applied immediately)
 *   IOCTL_AJ_GET_PROFILE  out: AJ_PROFILE
 * At load the profile is read from HKLM\SYSTEM\CurrentControlSet\Services\ajdrv\Parameters,
 * value "Profile" (REG_BINARY, sizeof(AJ_PROFILE)), so it survives reboots.
 *
 * Builds with the Windows Driver Kit or with MinGW-w64 (see build.ps1).
 *
 * Copyright (c) 2026 FrDevSpeefe. MIT License.
 */
#include <ntifs.h>
#include <ntddk.h>
#include <kbdmou.h>
#include <ntddmou.h>
#include "aj_transform.h"

#define AJ_TAG 'rdJA'
#define IOCTL_AJ_SET_PROFILE CTL_CODE(FILE_DEVICE_UNKNOWN, 0x800, METHOD_BUFFERED, FILE_WRITE_ACCESS)
#define IOCTL_AJ_GET_PROFILE CTL_CODE(FILE_DEVICE_UNKNOWN, 0x801, METHOD_BUFFERED, FILE_READ_ACCESS)

typedef struct _FILTER_EXTENSION {
    ULONG Kind; /* 1 = mouse filter, 2 = control device */
    PDEVICE_OBJECT Self;
    PDEVICE_OBJECT Lower;
    CONNECT_DATA UpperConnect;
    LONGLONG RemX;
    LONGLONG RemY;
    LONGLONG LastQpc; /* time of the previous batch, for the speed curve */
} FILTER_EXTENSION, *PFILTER_EXTENSION;

#define KIND_FILTER 1
#define KIND_CONTROL 2

static AJ_PROFILE g_Profile;
static KSPIN_LOCK g_Lock;
static PDEVICE_OBJECT g_Control;
static UNICODE_STRING g_LinkName;

DRIVER_INITIALIZE DriverEntry;
static DRIVER_ADD_DEVICE AjAddDevice;
static DRIVER_UNLOAD AjUnload;
static DRIVER_DISPATCH AjDispatchPass;
static DRIVER_DISPATCH AjDispatchInternal;
static DRIVER_DISPATCH AjDispatchPnp;
static DRIVER_DISPATCH AjDispatchPower;
static DRIVER_DISPATCH AjDispatchCreateClose;
static DRIVER_DISPATCH AjDispatchControl;

static void AjIdentity(AJ_PROFILE *p)
{
    RtlZeroMemory(p, sizeof(*p));
    p->version = AJ_PROFILE_VERSION;
    p->enabled = 0;
    p->cos_q32 = 4294967296LL;
    p->sin_q32 = 0;
    p->x_pos_q16 = p->x_neg_q16 = p->y_pos_q16 = p->y_neg_q16 = 65536;
}

static void AjLoadProfile(PUNICODE_STRING RegistryPath)
{
    OBJECT_ATTRIBUTES oa;
    HANDLE service = NULL, params = NULL;
    UNICODE_STRING sub, value;
    UCHAR buffer[sizeof(KEY_VALUE_PARTIAL_INFORMATION) + sizeof(AJ_PROFILE)];
    ULONG got = 0;
    PKEY_VALUE_PARTIAL_INFORMATION info = (PKEY_VALUE_PARTIAL_INFORMATION)buffer;

    InitializeObjectAttributes(&oa, RegistryPath, OBJ_CASE_INSENSITIVE | OBJ_KERNEL_HANDLE, NULL, NULL);
    if (!NT_SUCCESS(ZwOpenKey(&service, KEY_READ, &oa))) return;
    RtlInitUnicodeString(&sub, L"Parameters");
    InitializeObjectAttributes(&oa, &sub, OBJ_CASE_INSENSITIVE | OBJ_KERNEL_HANDLE, service, NULL);
    if (NT_SUCCESS(ZwOpenKey(&params, KEY_READ, &oa))) {
        RtlInitUnicodeString(&value, L"Profile");
        if (NT_SUCCESS(ZwQueryValueKey(params, &value, KeyValuePartialInformation, info, sizeof(buffer), &got)) &&
            info->Type == REG_BINARY && info->DataLength == sizeof(AJ_PROFILE)) {
            AJ_PROFILE p;
            RtlCopyMemory(&p, info->Data, sizeof(p));
            if (aj_profile_valid(&p)) g_Profile = p;
        }
        ZwClose(params);
    }
    ZwClose(service);
}

/* Runs at DISPATCH_LEVEL, called by the port driver with a batch of packets. */
static VOID AjServiceCallback(PDEVICE_OBJECT DeviceObject, PMOUSE_INPUT_DATA Start, PMOUSE_INPUT_DATA End, PULONG Consumed)
{
    PFILTER_EXTENSION ext = (PFILTER_EXTENSION)DeviceObject->DeviceExtension;
    AJ_PROFILE p;
    PMOUSE_INPUT_DATA d;

    KeAcquireSpinLockAtDpcLevel(&g_Lock);
    p = g_Profile;
    KeReleaseSpinLockFromDpcLevel(&g_Lock);

    if (p.enabled) {
        /* Time since the previous batch (milliseconds, Q16), like Raw Accel's per-call time. */
        long long dt_q16 = AJ_DT_MAX_Q16;
        if (p.curve_points >= 2) {
            LARGE_INTEGER freq;
            LARGE_INTEGER now = KeQueryPerformanceCounter(&freq);
            if (ext->LastQpc != 0 && freq.QuadPart > 0) {
                dt_q16 = (now.QuadPart - ext->LastQpc) * 1000LL * 65536LL / freq.QuadPart;
            }
            ext->LastQpc = now.QuadPart;
        }
        for (d = Start; d < End; ++d) {
            if (!(d->Flags & MOUSE_MOVE_ABSOLUTE) && (d->LastX != 0 || d->LastY != 0)) {
                long x = d->LastX, y = d->LastY;
                long long gain = aj_curve_gain(&p, x, y, dt_q16);
                aj_transform(&p, &ext->RemX, &ext->RemY, &x, &y, gain);
                d->LastX = x;
                d->LastY = y;
            }
        }
    }
    ((PSERVICE_CALLBACK_ROUTINE)(ULONG_PTR)ext->UpperConnect.ClassService)(ext->UpperConnect.ClassDeviceObject, Start, End, Consumed);
}

static NTSTATUS AjComplete(PIRP Irp, NTSTATUS status, ULONG_PTR info)
{
    Irp->IoStatus.Status = status;
    Irp->IoStatus.Information = info;
    IoCompleteRequest(Irp, IO_NO_INCREMENT);
    return status;
}

static NTSTATUS AjDispatchPass(PDEVICE_OBJECT DeviceObject, PIRP Irp)
{
    PFILTER_EXTENSION ext = (PFILTER_EXTENSION)DeviceObject->DeviceExtension;
    if (ext->Kind != KIND_FILTER) return AjComplete(Irp, STATUS_INVALID_DEVICE_REQUEST, 0);
    IoSkipCurrentIrpStackLocation(Irp);
    return IoCallDriver(ext->Lower, Irp);
}

static NTSTATUS AjDispatchInternal(PDEVICE_OBJECT DeviceObject, PIRP Irp)
{
    PFILTER_EXTENSION ext = (PFILTER_EXTENSION)DeviceObject->DeviceExtension;
    PIO_STACK_LOCATION stack = IoGetCurrentIrpStackLocation(Irp);
    if (ext->Kind != KIND_FILTER) return AjComplete(Irp, STATUS_INVALID_DEVICE_REQUEST, 0);
    if (stack->Parameters.DeviceIoControl.IoControlCode == IOCTL_INTERNAL_MOUSE_CONNECT) {
        PCONNECT_DATA connect;
        if (ext->UpperConnect.ClassService != NULL) return AjComplete(Irp, STATUS_SHARING_VIOLATION, 0);
        if (stack->Parameters.DeviceIoControl.InputBufferLength < sizeof(CONNECT_DATA)) return AjComplete(Irp, STATUS_INVALID_PARAMETER, 0);
        connect = (PCONNECT_DATA)stack->Parameters.DeviceIoControl.Type3InputBuffer;
        ext->UpperConnect = *connect;
        connect->ClassDeviceObject = ext->Self;
        connect->ClassService = (PVOID)(ULONG_PTR)AjServiceCallback;
    } else if (stack->Parameters.DeviceIoControl.IoControlCode == IOCTL_INTERNAL_MOUSE_DISCONNECT) {
        return AjComplete(Irp, STATUS_NOT_IMPLEMENTED, 0);
    }
    IoSkipCurrentIrpStackLocation(Irp);
    return IoCallDriver(ext->Lower, Irp);
}

static NTSTATUS AjDispatchPnp(PDEVICE_OBJECT DeviceObject, PIRP Irp)
{
    PFILTER_EXTENSION ext = (PFILTER_EXTENSION)DeviceObject->DeviceExtension;
    PIO_STACK_LOCATION stack = IoGetCurrentIrpStackLocation(Irp);
    NTSTATUS status;
    if (ext->Kind != KIND_FILTER) return AjComplete(Irp, STATUS_INVALID_DEVICE_REQUEST, 0);
    if (stack->MinorFunction == IRP_MN_REMOVE_DEVICE) {
        PDEVICE_OBJECT lower = ext->Lower;
        IoSkipCurrentIrpStackLocation(Irp);
        status = IoCallDriver(lower, Irp);
        IoDetachDevice(lower);
        IoDeleteDevice(DeviceObject);
        return status;
    }
    IoSkipCurrentIrpStackLocation(Irp);
    return IoCallDriver(ext->Lower, Irp);
}

static NTSTATUS AjDispatchPower(PDEVICE_OBJECT DeviceObject, PIRP Irp)
{
    PFILTER_EXTENSION ext = (PFILTER_EXTENSION)DeviceObject->DeviceExtension;
    if (ext->Kind != KIND_FILTER) return AjComplete(Irp, STATUS_INVALID_DEVICE_REQUEST, 0);
    PoStartNextPowerIrp(Irp);
    IoSkipCurrentIrpStackLocation(Irp);
    return PoCallDriver(ext->Lower, Irp);
}

static NTSTATUS AjDispatchCreateClose(PDEVICE_OBJECT DeviceObject, PIRP Irp)
{
    PFILTER_EXTENSION ext = (PFILTER_EXTENSION)DeviceObject->DeviceExtension;
    if (ext->Kind == KIND_FILTER) return AjDispatchPass(DeviceObject, Irp);
    if (IoGetCurrentIrpStackLocation(Irp)->MajorFunction == IRP_MJ_CREATE) {
        /* Administrators only. */
        SECURITY_SUBJECT_CONTEXT ctx;
        BOOLEAN admin;
        SeCaptureSubjectContext(&ctx);
        SeLockSubjectContext(&ctx);
        admin = SeTokenIsAdmin(SeQuerySubjectContextToken(&ctx));
        SeUnlockSubjectContext(&ctx);
        SeReleaseSubjectContext(&ctx);
        if (!admin) return AjComplete(Irp, STATUS_ACCESS_DENIED, 0);
    }
    return AjComplete(Irp, STATUS_SUCCESS, 0);
}

static NTSTATUS AjDispatchControl(PDEVICE_OBJECT DeviceObject, PIRP Irp)
{
    PFILTER_EXTENSION ext = (PFILTER_EXTENSION)DeviceObject->DeviceExtension;
    PIO_STACK_LOCATION stack = IoGetCurrentIrpStackLocation(Irp);
    ULONG code = stack->Parameters.DeviceIoControl.IoControlCode;
    KIRQL irql;
    if (ext->Kind == KIND_FILTER) return AjDispatchPass(DeviceObject, Irp);
    if (code == IOCTL_AJ_SET_PROFILE) {
        AJ_PROFILE p;
        if (stack->Parameters.DeviceIoControl.InputBufferLength != sizeof(AJ_PROFILE)) return AjComplete(Irp, STATUS_INVALID_PARAMETER, 0);
        RtlCopyMemory(&p, Irp->AssociatedIrp.SystemBuffer, sizeof(p));
        if (!aj_profile_valid(&p)) return AjComplete(Irp, STATUS_INVALID_PARAMETER, 0);
        KeAcquireSpinLock(&g_Lock, &irql);
        g_Profile = p;
        KeReleaseSpinLock(&g_Lock, irql);
        return AjComplete(Irp, STATUS_SUCCESS, 0);
    }
    if (code == IOCTL_AJ_GET_PROFILE) {
        if (stack->Parameters.DeviceIoControl.OutputBufferLength < sizeof(AJ_PROFILE)) return AjComplete(Irp, STATUS_BUFFER_TOO_SMALL, 0);
        KeAcquireSpinLock(&g_Lock, &irql);
        RtlCopyMemory(Irp->AssociatedIrp.SystemBuffer, &g_Profile, sizeof(AJ_PROFILE));
        KeReleaseSpinLock(&g_Lock, irql);
        return AjComplete(Irp, STATUS_SUCCESS, sizeof(AJ_PROFILE));
    }
    return AjComplete(Irp, STATUS_INVALID_DEVICE_REQUEST, 0);
}

static NTSTATUS AjAddDevice(PDRIVER_OBJECT DriverObject, PDEVICE_OBJECT Pdo)
{
    PDEVICE_OBJECT dev = NULL;
    PFILTER_EXTENSION ext;
    NTSTATUS status = IoCreateDevice(DriverObject, sizeof(FILTER_EXTENSION), NULL, FILE_DEVICE_MOUSE, 0, FALSE, &dev);
    if (!NT_SUCCESS(status)) return status;
    ext = (PFILTER_EXTENSION)dev->DeviceExtension;
    RtlZeroMemory(ext, sizeof(*ext));
    ext->Kind = KIND_FILTER;
    ext->Self = dev;
    ext->Lower = IoAttachDeviceToDeviceStack(dev, Pdo);
    if (ext->Lower == NULL) {
        IoDeleteDevice(dev);
        return STATUS_DEVICE_NOT_CONNECTED;
    }
    dev->Flags |= ext->Lower->Flags & (DO_BUFFERED_IO | DO_DIRECT_IO | DO_POWER_PAGABLE);
    dev->DeviceType = ext->Lower->DeviceType;
    dev->Characteristics = ext->Lower->Characteristics;
    dev->Flags &= ~DO_DEVICE_INITIALIZING;
    return STATUS_SUCCESS;
}

static VOID AjUnload(PDRIVER_OBJECT DriverObject)
{
    UNREFERENCED_PARAMETER(DriverObject);
    if (g_Control != NULL) {
        IoDeleteSymbolicLink(&g_LinkName);
        IoDeleteDevice(g_Control);
        g_Control = NULL;
    }
}

NTSTATUS DriverEntry(PDRIVER_OBJECT DriverObject, PUNICODE_STRING RegistryPath)
{
    ULONG i;
    UNICODE_STRING devName;
    NTSTATUS status;

    KeInitializeSpinLock(&g_Lock);
    AjIdentity(&g_Profile);
    AjLoadProfile(RegistryPath);

    for (i = 0; i <= IRP_MJ_MAXIMUM_FUNCTION; i++) DriverObject->MajorFunction[i] = AjDispatchPass;
    DriverObject->MajorFunction[IRP_MJ_CREATE] = AjDispatchCreateClose;
    DriverObject->MajorFunction[IRP_MJ_CLOSE] = AjDispatchCreateClose;
    DriverObject->MajorFunction[IRP_MJ_DEVICE_CONTROL] = AjDispatchControl;
    DriverObject->MajorFunction[IRP_MJ_INTERNAL_DEVICE_CONTROL] = AjDispatchInternal;
    DriverObject->MajorFunction[IRP_MJ_PNP] = AjDispatchPnp;
    DriverObject->MajorFunction[IRP_MJ_POWER] = AjDispatchPower;
    DriverObject->DriverExtension->AddDevice = AjAddDevice;
    DriverObject->DriverUnload = AjUnload;

    /* The control device is optional: the filter keeps working (with the boot profile) without it. */
    RtlInitUnicodeString(&devName, L"\\Device\\AimJusterDriver");
    RtlInitUnicodeString(&g_LinkName, L"\\DosDevices\\AimJusterDriver");
    status = IoCreateDevice(DriverObject, sizeof(FILTER_EXTENSION), &devName, FILE_DEVICE_UNKNOWN, FILE_DEVICE_SECURE_OPEN, FALSE, &g_Control);
    if (NT_SUCCESS(status)) {
        PFILTER_EXTENSION ext = (PFILTER_EXTENSION)g_Control->DeviceExtension;
        RtlZeroMemory(ext, sizeof(*ext));
        ext->Kind = KIND_CONTROL;
        ext->Self = g_Control;
        if (!NT_SUCCESS(IoCreateSymbolicLink(&g_LinkName, &devName))) {
            IoDeleteDevice(g_Control);
            g_Control = NULL;
        } else {
            g_Control->Flags &= ~DO_DEVICE_INITIALIZING;
        }
    }
    return STATUS_SUCCESS;
}
