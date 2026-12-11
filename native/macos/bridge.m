#import <AppKit/AppKit.h>
#import <CoreFoundation/CoreFoundation.h>
#include <dlfcn.h>
#include <stdint.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>

// Experimental IOKit user-device API. Resolve at runtime: not every SDK exposes the header.
// No private entitlement bypass, no automatic privilege escalation.
typedef CFTypeRef (*CreateFn)(CFAllocatorRef, CFDictionaryRef);
typedef int32_t (*ReportFn)(CFTypeRef, const uint8_t *, CFIndex);
static CreateFn create_device;
static ReportFn handle_report;
static CFTypeRef pads[4];
static char last_error[512];
static void *iokit;

// Game Pad collection: X/Y/Rx/Ry (signed 16 bit), Z/Rz (unsigned 8 bit),
// 11 buttons + padding, four-direction hat with null value 8 + padding.
static const uint8_t descriptor[] = {
    0x05,0x01,0x09,0x05,0xA1,0x01,
    0x09,0x30,0x09,0x31,0x09,0x33,0x09,0x34,
    0x16,0x00,0x80,0x26,0xFF,0x7F,0x75,0x10,0x95,0x04,0x81,0x02,
    0x09,0x32,0x09,0x35,0x15,0x00,0x26,0xFF,0x00,0x75,0x08,0x95,0x02,0x81,0x02,
    0x05,0x09,0x19,0x01,0x29,0x0B,0x15,0x00,0x25,0x01,0x75,0x01,0x95,0x0B,0x81,0x02,
    0x75,0x01,0x95,0x05,0x81,0x03,
    0x05,0x01,0x09,0x39,0x15,0x00,0x25,0x07,0x35,0x00,0x46,0x3B,0x01,0x65,0x14,
    0x75,0x04,0x95,0x01,0x81,0x42,0x65,0x00,0x75,0x04,0x95,0x01,0x81,0x03,0xC0
};
int pj_mac_hid_check(void) {
    if (create_device && handle_report) return 0;
    if (!iokit) iokit = dlopen("/System/Library/Frameworks/IOKit.framework/IOKit", RTLD_LAZY | RTLD_LOCAL);
    if (iokit) {
        create_device = (CreateFn)dlsym(iokit,"IOHIDUserDeviceCreate");
        handle_report = (ReportFn)dlsym(iokit,"IOHIDUserDeviceHandleReport");
    }
    if (!create_device || !handle_report) {
        snprintf(last_error,sizeof last_error,"IOHIDUserDevice symbols unavailable on this macOS version");
        return -1;
    }
    return 0;
}
const char *pj_mac_hid_error(void) { return last_error; }
int pj_mac_hid_send(uint32_t index,const uint8_t *report,size_t length) {
    if(index>=4 || !pads[index] || length!=13 || !report) {
        snprintf(last_error,sizeof last_error,"Invalid virtual HID report or disconnected output");return -1;
    }
    int32_t result=handle_report(pads[index],report,(CFIndex)length);
    if(result!=0) {snprintf(last_error,sizeof last_error,"IOHIDUserDeviceHandleReport P%u: 0x%08x",index+1,(unsigned)result);return -1;}
    return 0;
}
void pj_mac_hid_close(void) {
    const uint8_t neutral[13]={0,0,0,0,0,0,0,0,0,0,0,0,8};
    for (unsigned i=0;i<4;i++) if(pads[i]) {
        (void)handle_report(pads[i],neutral,sizeof neutral); CFRelease(pads[i]);pads[i]=NULL;
    }
}
int pj_mac_hid_create(uint32_t count) {
    if(count<2 || count>4) return -1;
    if (pads[0] || pads[1] || pads[2] || pads[3]) {snprintf(last_error,sizeof last_error,"Outputs already created");return -1;}
    if (pj_mac_hid_check()) return -1;
    @autoreleasepool {
        for(unsigned i=0;i<count;i++) {
            // Deliberately generic, never impersonate a licensed vendor's hardware identity.
            NSDictionary *properties=@{
                @"ReportDescriptor":[NSData dataWithBytes:descriptor length:sizeof descriptor],
                @"Manufacturer":@"Portable Joy", @"Product":[NSString stringWithFormat:@"Portable Joy Virtual P%u",i+1],
                @"SerialNumber":[NSString stringWithFormat:@"PJ-VIRTUAL-%u",i+1],
                @"Transport":@"Virtual", @"VendorID":@0, @"ProductID":@(i+1), @"VersionNumber":@1,
                @"PrimaryUsagePage":@1, @"PrimaryUsage":@5
            };
            pads[i]=create_device(kCFAllocatorDefault,(__bridge CFDictionaryRef)properties);
            if(!pads[i]) {snprintf(last_error,sizeof last_error,"macOS refused virtual HID P%u. Check system authorization/entitlements; this backend is experimental.",i+1);pj_mac_hid_close();return -1;}
            const uint8_t neutral[13]={0,0,0,0,0,0,0,0,0,0,0,0,8};
            if(pj_mac_hid_send(i,neutral,sizeof neutral)) {pj_mac_hid_close();return -1;}
        }
    }
    return 0;
}

// AppKit overlay and startup error. Called only on the desktop main thread.
@interface PJOverlayPanel : NSPanel
@end
@implementation PJOverlayPanel
- (BOOL)canBecomeKeyWindow { return NO; }
- (BOOL)canBecomeMainWindow { return NO; }
@end
static NSPanel *panel;
static NSTextField *label;
int pj_mac_overlay_create(void) {
    @autoreleasepool {
        if(panel) return -1;
        panel=[[PJOverlayPanel alloc] initWithContentRect:NSMakeRect(0,0,190,44)
            styleMask:NSWindowStyleMaskBorderless|NSWindowStyleMaskNonactivatingPanel
            backing:NSBackingStoreBuffered defer:NO];
        if(!panel) return -1;
        panel.releasedWhenClosed=NO;panel.opaque=NO;panel.backgroundColor=[NSColor colorWithSRGBRed:0.07 green:0.08 blue:0.10 alpha:1.0];
        panel.level=NSStatusWindowLevel;panel.ignoresMouseEvents=YES;panel.hidesOnDeactivate=NO;panel.hasShadow=NO;
        panel.collectionBehavior=NSWindowCollectionBehaviorCanJoinAllSpaces|NSWindowCollectionBehaviorFullScreenAuxiliary|NSWindowCollectionBehaviorIgnoresCycle;
        label=[NSTextField labelWithString:@""];label.textColor=NSColor.whiteColor;label.alignment=NSTextAlignmentCenter;label.lineBreakMode=NSLineBreakByTruncatingTail;
        [panel.contentView addSubview:label];
    }
    return 0;
}
void pj_mac_overlay_update(const uint8_t *text,size_t length,uint8_t corner,uint16_t scale,uint16_t margin_x,uint16_t margin_y,int32_t absolute_x,int32_t absolute_y,uint8_t opacity) {
    @autoreleasepool {
        if(!panel) return;
        if(!text) {[panel orderOut:nil];return;}
        panel.alphaValue=(CGFloat)opacity/100.0;
        NSScreen *screen=NSScreen.mainScreen;if(!screen)return;NSRect area=screen.visibleFrame;
        CGFloat w=190.0*scale/100.0,h=44.0*scale/100.0;
        CGFloat x=(corner%2)?NSMaxX(area)-w-margin_x:NSMinX(area)+margin_x;
        CGFloat y=(corner<2)?NSMaxY(area)-h-margin_y:NSMinY(area)+margin_y;
        // Legacy Qt position is measured from the top-left of the main screen.
        if(absolute_x>=0&&absolute_y>=0){x=NSMinX(screen.frame)+absolute_x;y=NSMaxY(screen.frame)-absolute_y-h;}
        x=MAX(NSMinX(area),MIN(x,NSMaxX(area)-w));
        y=MAX(NSMinY(area),MIN(y,NSMaxY(area)-h));
        [panel setFrame:NSMakeRect(x,y,w,h) display:NO];
        label.stringValue=[[NSString alloc] initWithBytes:text length:length encoding:NSUTF8StringEncoding]?:@"";
        CGFloat fontSize=MIN(18.0*scale/100.0,(w-10)/MAX(1,label.stringValue.length)*1.55);
        label.font=[NSFont systemFontOfSize:MAX(8.0,fontSize) weight:NSFontWeightSemibold];
        label.frame=NSMakeRect(5,(h-label.intrinsicContentSize.height)/2,w-10,label.intrinsicContentSize.height);
        if(!panel.visible)[panel orderFrontRegardless];
    }
}
void pj_mac_overlay_close(void) { @autoreleasepool { [panel orderOut:nil];[panel close];label=nil;panel=nil; } }
void pj_mac_alert(const uint8_t *message,size_t length) {
    @autoreleasepool {
        [NSApplication sharedApplication];NSAlert *alert=[NSAlert new];alert.messageText=@"Portable Joy";
        alert.informativeText=[[NSString alloc] initWithBytes:message length:length encoding:NSUTF8StringEncoding]?:@"Startup error";
        alert.alertStyle=NSAlertStyleCritical;[alert addButtonWithTitle:@"OK"];[alert runModal];
    }
}

// The same descriptor is used by the legacy and CoreHID adapters.
const uint8_t *pj_mac_descriptor(size_t *length) { *length=sizeof descriptor; return descriptor; }
int pj_mac_corehid_available(void) { if (@available(macOS 15.0,*)) return 1; return 0; }

#import <IOKit/hid/IOHIDManager.h>
#import <IOKit/hidsystem/IOHIDLib.h>
#import <Security/SecTask.h>

// These checks report the current executable's authorization, not a grant.
int pj_mac_input_access(void) {
    IOHIDAccessType value=IOHIDCheckAccess(kIOHIDRequestTypeListenEvent);
    if(value==kIOHIDAccessTypeGranted) return 0;
    if(value==kIOHIDAccessTypeDenied) return 1;
    return 2;
}
int pj_mac_request_input_access(void) { return IOHIDRequestAccess(kIOHIDRequestTypeListenEvent)?1:0; }
int pj_mac_virtual_entitlement(void) {
    SecTaskRef task=SecTaskCreateFromSelf(kCFAllocatorDefault);
    if(!task) return -1;
    CFErrorRef error=NULL;
    CFTypeRef value=SecTaskCopyValueForEntitlement(task,CFSTR("com.apple.developer.hid.virtual.device"),&error);
    int result=value && CFGetTypeID(value)==CFBooleanGetTypeID() && CFBooleanGetValue(value)?1:0;
    if(error) { CFRelease(error); if(!value) result=-1; }
    if(value) CFRelease(value);
    CFRelease(task); return result;
}
// Match a known SDL serial against IOKit properties. Unknown serials are never
// promoted to physical devices based on the name or model alone.
int pj_mac_physical_origin(uint16_t vid,uint16_t pid,const uint8_t *serial,size_t length) {
    if(!vid||!serial||!length) return 0;
    @autoreleasepool {
        NSString *wanted=[[NSString alloc] initWithBytes:serial length:length encoding:NSUTF8StringEncoding];
        if(!wanted.length) return 0;
        IOHIDManagerRef manager=IOHIDManagerCreate(kCFAllocatorDefault,kIOHIDOptionsTypeNone);
        if(!manager) return 0;
        NSDictionary *matching=@{@"VendorID":@(vid),@"ProductID":@(pid)};
        IOHIDManagerSetDeviceMatching(manager,(__bridge CFDictionaryRef)matching);
        CFSetRef devices=IOHIDManagerCopyDevices(manager);
        int found=0;
        if(devices) {
            for(id item in (__bridge NSSet *)devices) {
                IOHIDDeviceRef device=(__bridge IOHIDDeviceRef)item;
                id value=(__bridge id)IOHIDDeviceGetProperty(device,CFSTR("SerialNumber"));
                if(![value isKindOfClass:NSString.class]||![value isEqualToString:wanted]) continue;
                id transport=(__bridge id)IOHIDDeviceGetProperty(device,CFSTR("Transport"));
                if(![transport isKindOfClass:NSString.class]) continue;
                NSString *kind=[transport lowercaseString];
                if([kind containsString:@"virtual"]) { found=-1; break; }
                if([kind isEqualToString:@"usb"]||[kind hasPrefix:@"bluetooth"]) found=1;
            }
            CFRelease(devices);
        }
        CFRelease(manager); return found;
    }
}

// Read the system HID inventory. Do not open or seize another application's devices.
// Each bit identifies one Portable Joy virtual controller by its exact serial and product.
int pj_mac_virtual_visibility(void) {
    @autoreleasepool {
        IOHIDManagerRef manager=IOHIDManagerCreate(kCFAllocatorDefault,kIOHIDOptionsTypeNone);
        if(!manager)return -1;
        IOHIDManagerSetDeviceMatching(manager,(__bridge CFDictionaryRef)@{@"PrimaryUsagePage":@1,@"PrimaryUsage":@5});
        CFSetRef devices=IOHIDManagerCopyDevices(manager);
        if(!devices){CFRelease(manager);return -1;}
        int mask=0;
        for(id item in (__bridge NSSet *)devices){
            IOHIDDeviceRef device=(__bridge IOHIDDeviceRef)item;
            id serial=(__bridge id)IOHIDDeviceGetProperty(device,CFSTR("SerialNumber"));
            id product=(__bridge id)IOHIDDeviceGetProperty(device,CFSTR("Product"));
            if(![serial isKindOfClass:NSString.class]||![product isKindOfClass:NSString.class])continue;
            for(unsigned i=1;i<=4;i++){
                if([serial isEqualToString:[NSString stringWithFormat:@"PJ-VIRTUAL-%u",i]]&&[product isEqualToString:[NSString stringWithFormat:@"Portable Joy Virtual P%u",i]])mask|=1<<(i-1);
            }
        }
        CFRelease(devices);CFRelease(manager);return mask;
    }
}

// Poll only the requested control. The Rust worker owns the explicit arm state.
#import <CoreGraphics/CoreGraphics.h>
int pj_mac_desktop_cursor(double *x,double *y) {
    if(!x || !y || !CGPreflightListenEventAccess()) return -1;
    CGEventRef event=CGEventCreate(NULL);
    if(!event) return -1;
    CGPoint p=CGEventGetLocation(event);CFRelease(event);
    *x=p.x;*y=p.y;return 0;
}
int pj_mac_desktop_key(uint16_t code) {return CGEventSourceKeyState(kCGEventSourceStateHIDSystemState,code)?1:0;}
int pj_mac_desktop_button(uint32_t code) {return CGEventSourceButtonState(kCGEventSourceStateHIDSystemState,(CGMouseButton)code)?1:0;}

// Listen-only pointer events. The worker owns the run loop and this allocation.
// No keyboard events, event suppression, input history or automatic re-enable.
#include <stdlib.h>
#include <limits.h>
#include <stdbool.h>
typedef struct {
    CFMachPortRef tap;
    CFRunLoopSourceRef source;
    CFRunLoopRef loop;
    int64_t x, y;
    unsigned events;
    bool failed;
} PJRelative;
static CGEventRef pj_relative_event(CGEventTapProxy proxy, CGEventType type, CGEventRef event, void *context) {
    (void)proxy;
    PJRelative *r = context;
    if (type == kCGEventTapDisabledByTimeout || type == kCGEventTapDisabledByUserInput) {
        r->failed = true;
        return event;
    }
    if (!event || r->failed) return event;
    if (++r->events > 512) { r->failed = true; return event; }
    int64_t x = CGEventGetIntegerValueField(event, kCGMouseEventDeltaX);
    int64_t y = CGEventGetIntegerValueField(event, kCGMouseEventDeltaY);
    int64_t nextX, nextY;
    if (__builtin_add_overflow(r->x, x, &nextX) || __builtin_add_overflow(r->y, y, &nextY)) r->failed = true;
    else { r->x = nextX; r->y = nextY; }
    return event;
}
void pj_mac_relative_close(void *handle) {
    PJRelative *r = handle;
    if (!r) return;
    if (r->tap) CGEventTapEnable(r->tap, false);
    if (r->source) {
        if (r->loop) CFRunLoopRemoveSource(r->loop, r->source, CFSTR("PortableJoyRelativeMouse"));
        CFRunLoopSourceInvalidate(r->source); CFRelease(r->source);
    }
    if (r->tap) { CFMachPortInvalidate(r->tap); CFRelease(r->tap); }
    if (r->loop) CFRelease(r->loop);
    free(r);
}
void *pj_mac_relative_open(void) {
    if (!CGPreflightListenEventAccess()) return NULL;
    PJRelative *r = calloc(1, sizeof *r);
    if (!r) return NULL;
    CGEventMask mask = CGEventMaskBit(kCGEventMouseMoved) | CGEventMaskBit(kCGEventLeftMouseDragged) |
        CGEventMaskBit(kCGEventRightMouseDragged) | CGEventMaskBit(kCGEventOtherMouseDragged);
    r->tap = CGEventTapCreate(kCGSessionEventTap, kCGTailAppendEventTap, kCGEventTapOptionListenOnly, mask, pj_relative_event, r);
    if (!r->tap) { pj_mac_relative_close(r); return NULL; }
    r->source = CFMachPortCreateRunLoopSource(kCFAllocatorDefault, r->tap, 0);
    if (!r->source) { pj_mac_relative_close(r); return NULL; }
    r->loop = CFRunLoopGetCurrent(); CFRetain(r->loop);
    CFRunLoopAddSource(r->loop, r->source, CFSTR("PortableJoyRelativeMouse"));
    CGEventTapEnable(r->tap, true);
    return r;
}
int pj_mac_relative_sample(void *handle, int64_t *x, int64_t *y) {
    PJRelative *r = handle;
    if (!r || !x || !y || CFRunLoopGetCurrent() != r->loop || !CGPreflightListenEventAccess()) return -1;
    // Bound the work per tick. A continuous event stream must not starve routing.
    // A saturated queue fails closed rather than applying late movement.
    unsigned processed = 0;
    while (processed < 512 && CFRunLoopRunInMode(CFSTR("PortableJoyRelativeMouse"), 0.0, true) == kCFRunLoopRunHandledSource) processed++;
    if (processed == 512 || r->failed || !CGEventTapIsEnabled(r->tap)) return -1;
    *x = r->x; *y = r->y; r->x = 0; r->y = 0; r->events = 0;
    return 0;
}

// GameController does not expose a stable HID serial for this comparison.
// Report counts and exact name candidates, not verified identities.
#import <GameController/GameController.h>
int pj_mac_gc_visibility(uint32_t *total, uint32_t *nameMask, uint32_t *manufacturerCount) {
    if (!total || !nameMask || !manufacturerCount || ![NSThread isMainThread]) return -1;
    @autoreleasepool {
        (void)[GCController controllers];
        CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.25, false);
        NSArray<GCController *> *controllers = [GCController controllers];
        *total = (uint32_t)controllers.count; *nameMask = 0; *manufacturerCount = 0;
        for (GCController *controller in controllers) {
            NSString *name = controller.vendorName;
            if ([name isEqualToString:@"Portable Joy"]) (*manufacturerCount)++;
            for (unsigned i = 1; i <= 4; i++) {
                if ([name isEqualToString:[NSString stringWithFormat:@"Portable Joy Virtual P%u", i]]) *nameMask |= 1u << (i-1);
            }
        }
        return 0;
    }
}

// Explicit probe only. Open exactly one matching Portable Joy device, never seize
// another device. Reject duplicate markers and close the client on every path.
int pj_mac_feedback_probe(uint32_t slot, uint16_t low, uint16_t high) {
    if (slot < 1 || slot > 4) return -1;
    @autoreleasepool {
        IOHIDManagerRef manager = IOHIDManagerCreate(kCFAllocatorDefault, kIOHIDOptionsTypeNone);
        if (!manager) return -1;
        IOHIDManagerSetDeviceMatching(manager, (__bridge CFDictionaryRef)@{@"PrimaryUsagePage":@1, @"PrimaryUsage":@5});
        CFSetRef devices = IOHIDManagerCopyDevices(manager);
        IOHIDDeviceRef target = NULL;
        unsigned matches = 0;
        if (devices) for (id item in (__bridge NSSet *)devices) {
            IOHIDDeviceRef device = (__bridge IOHIDDeviceRef)item;
            id serial = (__bridge id)IOHIDDeviceGetProperty(device, CFSTR("SerialNumber"));
            id product = (__bridge id)IOHIDDeviceGetProperty(device, CFSTR("Product"));
            id maker = (__bridge id)IOHIDDeviceGetProperty(device, CFSTR("Manufacturer"));
            id transport = (__bridge id)IOHIDDeviceGetProperty(device, CFSTR("Transport"));
            if ([serial isEqual:[NSString stringWithFormat:@"PJ-VIRTUAL-%u",slot]] &&
                [product isEqual:[NSString stringWithFormat:@"Portable Joy Virtual P%u",slot]] &&
                [maker isEqual:@"Portable Joy"] && [transport isKindOfClass:NSString.class] &&
                [[transport lowercaseString] isEqualToString:@"virtual"]) { target = device; matches++; }
        }
        int result = -1;
        if (matches == 1 && IOHIDDeviceOpen(target, kIOHIDOptionsTypeNone) == kIOReturnSuccess) {
            const uint8_t report[4] = {(uint8_t)low, (uint8_t)(low>>8), (uint8_t)high, (uint8_t)(high>>8)};
            IOReturn code = IOHIDDeviceSetReport(target, kIOHIDReportTypeOutput, 0, report, sizeof report);
            IOReturn closed = IOHIDDeviceClose(target, kIOHIDOptionsTypeNone);
            result = (code == kIOReturnSuccess && closed == kIOReturnSuccess) ? 0 : -2;
        }
        if (devices) CFRelease(devices);
        CFRelease(manager);
        return result;
    }
}
