// One raw mouse receiver, owned by the worker's input thread.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <stdint.h>
#include <stddef.h>
#include <stdlib.h>

#define PJ_PACKET_LIMIT 4096u
#define PJ_DELTA_LIMIT 16777216LL
static const WCHAR window_class[] = L"PortableJoy.RawMouse.1";

typedef struct {
    HWND window;
    int64_t x, y;
    unsigned packets;
    BOOL failed;
} PjRawMouse;

static LRESULT CALLBACK receive(HWND window, UINT message, WPARAM w, LPARAM l) {
    if (message == WM_NCCREATE) {
        CREATESTRUCTW *create = (CREATESTRUCTW *)l;
        SetWindowLongPtrW(window, GWLP_USERDATA, (LONG_PTR)create->lpCreateParams);
    }
    PjRawMouse *mouse = (PjRawMouse *)GetWindowLongPtrW(window, GWLP_USERDATA);
    if (message == WM_INPUT && mouse) {
        RAWINPUT input;
        UINT size = sizeof(input);
        UINT read = GetRawInputData((HRAWINPUT)l, RID_INPUT, &input, &size, sizeof(RAWINPUTHEADER));
        if (read == (UINT)-1 || read < sizeof(RAWINPUTHEADER)) {
            mouse->failed = TRUE;
        } else if (input.header.dwType == RIM_TYPEMOUSE) {
            if (read < offsetof(RAWINPUT, data) + sizeof(RAWMOUSE) || ++mouse->packets > PJ_PACKET_LIMIT) {
                mouse->failed = TRUE;
            } else if (!mouse->failed && !(input.data.mouse.usFlags & MOUSE_MOVE_ABSOLUTE)) {
                mouse->x += input.data.mouse.lLastX;
                mouse->y += input.data.mouse.lLastY;
                if (mouse->x > PJ_DELTA_LIMIT || mouse->x < -PJ_DELTA_LIMIT ||
                    mouse->y > PJ_DELTA_LIMIT || mouse->y < -PJ_DELTA_LIMIT) mouse->failed = TRUE;
            }
        }
        // Windows requires the default procedure for foreground raw-input cleanup.
    }
    return DefWindowProcW(window, message, w, l);
}

void *pj_raw_mouse_open(void) {
    HINSTANCE instance = GetModuleHandleW(NULL);
    WNDCLASSW cls = {0};
    cls.lpfnWndProc = receive;
    cls.hInstance = instance;
    cls.lpszClassName = window_class;
    if (!RegisterClassW(&cls) && GetLastError() != ERROR_CLASS_ALREADY_EXISTS) return NULL;
    PjRawMouse *mouse = (PjRawMouse *)calloc(1, sizeof(*mouse));
    if (!mouse) return NULL;
    mouse->window = CreateWindowExW(0, window_class, L"", 0, 0, 0, 0, 0,
                                    HWND_MESSAGE, NULL, instance, mouse);
    if (!mouse->window) { free(mouse); return NULL; }
    RAWINPUTDEVICE device = { 1, 2, RIDEV_INPUTSINK, mouse->window };
    if (!RegisterRawInputDevices(&device, 1, sizeof(device))) {
        DestroyWindow(mouse->window);
        free(mouse);
        return NULL;
    }
    return mouse;
}

// SDL can dispatch messages before this call. The window procedure stores only the sum.
int pj_raw_mouse_sample(void *handle, int64_t *x, int64_t *y) {
    PjRawMouse *mouse = (PjRawMouse *)handle;
    if (!mouse || !x || !y) return -1;
    MSG msg;
    unsigned count = 0;
    while (count < PJ_PACKET_LIMIT && PeekMessageW(&msg, mouse->window, WM_INPUT, WM_INPUT, PM_REMOVE)) {
        DispatchMessageW(&msg);
        ++count;
    }
    if (count == PJ_PACKET_LIMIT && PeekMessageW(&msg, mouse->window, WM_INPUT, WM_INPUT, PM_NOREMOVE)) mouse->failed = TRUE;
    *x = mouse->failed ? 0 : mouse->x;
    *y = mouse->failed ? 0 : mouse->y;
    BOOL failed = mouse->failed;
    mouse->x = mouse->y = 0;
    mouse->packets = 0;
    mouse->failed = FALSE;
    return failed ? -1 : 0;
}

void pj_raw_mouse_close(void *handle) {
    PjRawMouse *mouse = (PjRawMouse *)handle;
    if (!mouse) return;
    RAWINPUTDEVICE device = { 1, 2, RIDEV_REMOVE, NULL };
    RegisterRawInputDevices(&device, 1, sizeof(device));
    DestroyWindow(mouse->window);
    free(mouse);
}
