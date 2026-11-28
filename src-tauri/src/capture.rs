//! 自绘截图：用 GDI BitBlt 抓取屏幕指定区域，返回 RGBA 像素。
//! 调用方负责把像素写入剪贴板。

#[cfg(windows)]
pub fn grab(x: i32, y: i32, w: i32, h: i32) -> Result<(usize, usize, Vec<u8>), String> {
    use std::ffi::c_void;
    use windows_sys::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits,
        GetDC, ReleaseDC, SelectObject, BI_RGB, BITMAPINFO, DIB_RGB_COLORS, HBITMAP, HDC,
        SRCCOPY,
    };

    if w <= 0 || h <= 0 {
        return Err("截图区域无效".to_string());
    }

    unsafe {
        let screen_dc: HDC = GetDC(std::ptr::null_mut());
        if screen_dc.is_null() {
            return Err("无法获取屏幕 DC".to_string());
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        let bitmap: HBITMAP = CreateCompatibleBitmap(screen_dc, w, h);
        let old = SelectObject(mem_dc, bitmap);

        if BitBlt(mem_dc, 0, 0, w, h, screen_dc, x, y, SRCCOPY) == 0 {
            SelectObject(mem_dc, old);
            DeleteObject(bitmap);
            DeleteDC(mem_dc);
            ReleaseDC(std::ptr::null_mut(), screen_dc);
            return Err("抓屏失败".to_string());
        }

        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = std::mem::size_of::<windows_sys::Win32::Graphics::Gdi::BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = w;
        info.bmiHeader.biHeight = -h; // top-down
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;

        let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
        let ok = GetDIBits(
            mem_dc,
            bitmap,
            0,
            h as u32,
            bgra.as_mut_ptr() as *mut c_void,
            &mut info,
            DIB_RGB_COLORS,
        );

        SelectObject(mem_dc, old);
        DeleteObject(bitmap);
        DeleteDC(mem_dc);
        ReleaseDC(std::ptr::null_mut(), screen_dc);

        if ok == 0 {
            return Err("读取像素失败".to_string());
        }

        // BGRA -> RGBA
        for px in bgra.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        Ok((w as usize, h as usize, bgra))
    }
}

#[cfg(not(windows))]
pub fn grab(_x: i32, _y: i32, _w: i32, _h: i32) -> Result<(usize, usize, Vec<u8>), String> {
    Err("自绘截图目前仅支持 Windows".to_string())
}
