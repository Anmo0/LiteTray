//! One-frame window capture through Windows.Graphics.Capture (works for DirectX windows, which
//! PrintWindow/BitBlt return black for). Used to photograph Wallpaper Engine's wallpaper.

use std::time::{Duration, Instant};
use windows::core::{Interface, Result};
use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;

/// A captured frame: BGRA rows, top-down.
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

/// Grabs one frame of `hwnd` (a top-level window). Blocks up to ~2 s.
pub fn window(hwnd: HWND) -> Result<Frame> {
    unsafe {
        let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        let item: GraphicsCaptureItem = interop.CreateForWindow(hwnd)?;
        let mut dev: Option<ID3D11Device> = None;
        let mut ctx: Option<ID3D11DeviceContext> = None;
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut dev),
            None,
            Some(&mut ctx),
        )?;
        let (dev, ctx) = (dev.unwrap(), ctx.unwrap());
        let d3d: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dev.cast::<IDXGIDevice>()?)?.cast()?;
        let size = item.Size()?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&d3d, DirectXPixelFormat::B8G8R8A8UIntNormalized, 1, size)?;
        let session = pool.CreateCaptureSession(&item)?;
        let _ = session.SetIsBorderRequired(false);
        let _ = session.SetIsCursorCaptureEnabled(false);
        session.StartCapture()?;
        let deadline = Instant::now() + Duration::from_secs(2);
        let frame = loop {
            if let Ok(f) = pool.TryGetNextFrame() {
                break f;
            }
            if Instant::now() > deadline {
                let _ = session.Close();
                return Err(windows::core::Error::from(windows::Win32::Foundation::E_FAIL));
            }
            std::thread::sleep(Duration::from_millis(30));
        };
        let tex: ID3D11Texture2D = frame.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        tex.GetDesc(&mut desc);
        desc.Usage = D3D11_USAGE_STAGING;
        desc.BindFlags = 0;
        desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        desc.MiscFlags = 0;
        let mut staging: Option<ID3D11Texture2D> = None;
        dev.CreateTexture2D(&desc, None, Some(&mut staging))?;
        let staging = staging.unwrap();
        ctx.CopyResource(&staging, &tex);
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        ctx.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
        let (w, h) = (desc.Width, desc.Height);
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        for y in 0..h as usize {
            let src = std::slice::from_raw_parts((map.pData as *const u8).add(y * map.RowPitch as usize), w as usize * 4);
            bgra[y * w as usize * 4..(y + 1) * w as usize * 4].copy_from_slice(src);
        }
        ctx.Unmap(&staging, 0);
        let _ = frame.Close();
        let _ = session.Close();
        let _ = pool.Close();
        Ok(Frame { width: w, height: h, bgra })
    }
}

impl Frame {
    /// Copies the `w`×`h` area at (`x`,`y`) (clamped to the frame).
    pub fn crop(&self, x: i32, y: i32, w: u32, h: u32) -> Frame {
        let x0 = x.clamp(0, self.width as i32) as u32;
        let y0 = y.clamp(0, self.height as i32) as u32;
        let w = w.min(self.width - x0);
        let h = h.min(self.height - y0);
        let mut bgra = Vec::with_capacity((w * h * 4) as usize);
        for row in y0..y0 + h {
            let s = ((row * self.width + x0) * 4) as usize;
            bgra.extend_from_slice(&self.bgra[s..s + (w * 4) as usize]);
        }
        Frame { width: w, height: h, bgra }
    }

    /// True when every pixel is (near) black: nothing was rendered.
    pub fn is_blank(&self) -> bool {
        self.bgra.chunks_exact(4).step_by(97).all(|p| p[0] < 4 && p[1] < 4 && p[2] < 4)
    }

    /// Writes a 24-bit BMP (Windows wallpaper accepts it; no image library needed).
    pub fn save_bmp(&self, path: &std::path::Path) -> std::io::Result<()> {
        let row = (self.width * 3 + 3) & !3;
        let data = row * self.height;
        let mut out = Vec::with_capacity(54 + data as usize);
        out.extend_from_slice(b"BM");
        out.extend_from_slice(&(54 + data).to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&54u32.to_le_bytes());
        out.extend_from_slice(&40u32.to_le_bytes());
        out.extend_from_slice(&(self.width as i32).to_le_bytes());
        out.extend_from_slice(&(self.height as i32).to_le_bytes()); // bottom-up: the form every decoder reads
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&24u16.to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&data.to_le_bytes());
        out.extend_from_slice(&[0; 16]);
        for y in (0..self.height).rev() {
            let s = (y * self.width * 4) as usize;
            for p in self.bgra[s..s + (self.width * 4) as usize].chunks_exact(4) {
                out.extend_from_slice(&p[..3]);
            }
            out.resize(out.len() + (row - self.width * 3) as usize, 0);
        }
        std::fs::write(path, out)
    }
}
