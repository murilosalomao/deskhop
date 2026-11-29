//! Windows-only input helpers: raw (relative) mouse movement and cursor placement.

use std::sync::{OnceLock, mpsc};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_SCROLL};
use windows::Win32::UI::Input::{
    GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT,
    RIDEV_INPUTSINK, RIM_TYPEMOUSE, RegisterRawInputDevices,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetCursorPos, GetMessageW, HWND_MESSAGE, MSG,
    RegisterClassW, SetCursorPos, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_INPUT,
    WNDCLASSW,
};
use windows::core::w;

type MouseCallback = Box<dyn Fn(i32, i32) + Send + Sync>;

/// `window_proc` is called by Windows and cannot capture variables, so the callback
/// lives in a global that is set once.
static CALLBACK: OnceLock<MouseCallback> = OnceLock::new();

/// Calls `callback(dx, dy)` every time the physical mouse moves, no matter where the
/// pointer is, even when it is frozen or stuck against a screen edge.
///
/// The values are raw sensor counts (before Windows applies pointer acceleration),
/// with `dy` growing downwards. Can only be started once per program.
pub fn watch_raw_mouse(callback: impl Fn(i32, i32) + Send + Sync + 'static) -> Result<(), String> {
    CALLBACK
        .set(Box::new(callback))
        .map_err(|_| "the raw mouse is already being watched".to_string())?;

    // The thread tells us whether the setup worked before we return.
    let (ready_sender, ready_receiver) = mpsc::channel::<Result<(), String>>();

    std::thread::spawn(move || {
        // SAFETY: standard Win32 setup, done on the thread that will run the message loop.
        if let Err(error) = unsafe { create_window_and_register() } {
            let _ = ready_sender.send(Err(error));
            return;
        }
        let _ = ready_sender.send(Ok(()));

        // The message loop: wait for a message, hand it to `window_proc`.
        // SAFETY: `message` is a valid MSG for the whole loop.
        unsafe {
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    });

    ready_receiver
        .recv()
        .map_err(|_| "the raw mouse thread stopped".to_string())?
}

/// True while the ScrollLock key is physically held down.
///
/// Asks Windows directly, so it works even when no input hook is running.
pub fn scroll_lock_held() -> bool {
    // SAFETY: plain Win32 call with a virtual key code.
    let state = unsafe { GetAsyncKeyState(VK_SCROLL.0 as i32) };

    // The most significant bit (the sign) is set while the key is down.
    state < 0
}

/// Where the real pointer is right now, on the virtual desktop.
pub fn cursor_pos() -> Result<(i32, i32), String> {
    let mut point = POINT::default();

    // SAFETY: `point` is a valid POINT that Windows fills in.
    unsafe { GetCursorPos(&mut point) }.map_err(|error| error.to_string())?;

    Ok((point.x, point.y))
}

/// Moves the real pointer to an absolute position on the virtual desktop.
pub fn set_cursor_pos(x: i32, y: i32) -> Result<(), String> {
    // SAFETY: plain Win32 call with two integers.
    unsafe { SetCursorPos(x, y) }.map_err(|error| error.to_string())
}

/// Creates the hidden window and asks Windows to send it raw mouse data.
///
/// # Safety
/// Must be called on the thread that will run the message loop.
unsafe fn create_window_and_register() -> Result<(), String> {
    let instance = unsafe { GetModuleHandleW(None) }.map_err(|error| error.to_string())?;

    let class = WNDCLASSW {
        lpfnWndProc: Some(window_proc),
        hInstance: instance.into(),
        lpszClassName: w!("deskhop_raw_mouse"),
        ..Default::default()
    };
    unsafe { RegisterClassW(&class) };

    // A message-only window: invisible, it just receives messages.
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("deskhop_raw_mouse"),
            w!("deskhop"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance.into()),
            None,
        )
    }
    .map_err(|error| error.to_string())?;

    // Usage page 1, usage 2 = mouse. INPUTSINK: deliver even when we are not in focus.
    let device = RAWINPUTDEVICE {
        usUsagePage: 0x01,
        usUsage: 0x02,
        dwFlags: RIDEV_INPUTSINK,
        hwndTarget: hwnd,
    };
    unsafe { RegisterRawInputDevices(&[device], std::mem::size_of::<RAWINPUTDEVICE>() as u32) }
        .map_err(|error| error.to_string())
}

/// Windows calls this for every message sent to our hidden window.
unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_INPUT {
        let mut raw: RAWINPUT = unsafe { std::mem::zeroed() };
        let mut size = std::mem::size_of::<RAWINPUT>() as u32;

        // SAFETY: `raw` is large enough for a mouse packet and `size` says how large it is.
        let copied = unsafe {
            GetRawInputData(
                HRAWINPUT(lparam.0 as *mut _),
                RID_INPUT,
                Some(&mut raw as *mut RAWINPUT as *mut _),
                &mut size,
                std::mem::size_of::<RAWINPUTHEADER>() as u32,
            )
        };

        if copied != u32::MAX && raw.header.dwType == RIM_TYPEMOUSE.0 {
            // SAFETY: dwType says this packet holds mouse data.
            let mouse = unsafe { raw.data.mouse };

            if let Some(callback) = CALLBACK.get() {
                callback(mouse.lLastX, mouse.lLastY);
            }
        }
    }

    // SAFETY: plain pass-through to the default handler.
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}
