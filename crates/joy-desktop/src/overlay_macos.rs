use std::ptr;
unsafe extern "C" {
    fn pj_mac_overlay_create() -> i32;
    fn pj_mac_overlay_update(
        text: *const u8,
        length: usize,
        corner: u8,
        scale: u16,
        margin_x: u16,
        margin_y: u16,
        absolute_x: i32,
        absolute_y: i32,
        opacity: u8,
    );
    fn pj_mac_overlay_close();
}
pub struct Overlay {
    last: Option<(String, u8, u16, u16, u16, Option<[i32; 2]>, u8)>,
}
impl Overlay {
    pub fn new() -> Result<Self, String> {
        if unsafe { pj_mac_overlay_create() } == 0 {
            Ok(Self { last: None })
        } else {
            Err("Cannot create AppKit overlay".into())
        }
    }
    pub fn update(
        &mut self,
        text: Option<&str>,
        corner: u8,
        scale: u16,
        margin_x: u16,
        margin_y: u16,
        absolute: Option<[i32; 2]>,
        opacity: u8,
    ) {
        let next = text.map(|t| {
            (
                t.to_owned(),
                corner,
                scale,
                margin_x,
                margin_y,
                absolute,
                opacity,
            )
        });
        let [x, y] = absolute.unwrap_or([-1, -1]);
        // Re-evaluate screen geometry while visible (Spaces or display changes).
        if next.is_some() || self.last != next {
            unsafe {
                match text {
                    Some(t) => pj_mac_overlay_update(
                        t.as_ptr(),
                        t.len(),
                        corner,
                        scale,
                        margin_x,
                        margin_y,
                        x,
                        y,
                        opacity,
                    ),
                    None => pj_mac_overlay_update(
                        ptr::null(),
                        0,
                        corner,
                        scale,
                        margin_x,
                        margin_y,
                        x,
                        y,
                        opacity,
                    ),
                }
            }
        }
        self.last = next;
    }
}
impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            pj_mac_overlay_close();
        }
    }
}
