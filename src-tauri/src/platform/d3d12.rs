use ::windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use ::windows::Win32::Graphics::Direct3D12::{
    D3D12CreateDevice, ID3D12Device, D3D12_FEATURE, D3D12_FEATURE_D3D12_OPTIONS16,
    D3D12_FEATURE_D3D12_OPTIONS7, D3D12_FEATURE_DATA_D3D12_OPTIONS16,
    D3D12_FEATURE_DATA_D3D12_OPTIONS7, D3D12_FEATURE_DATA_SHADER_MODEL, D3D12_FEATURE_SHADER_MODEL,
    D3D12_MESH_SHADER_TIER_NOT_SUPPORTED, D3D_SHADER_MODEL,
};
use ::windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
};

const SHADER_MODELS: std::ops::RangeInclusive<i32> = 0x60..=0x69;

pub(super) fn graphics_features() -> super::GraphicsFeatures {
    let mut out = super::GraphicsFeatures::default();
    let Some(device) = main_device() else {
        return out;
    };
    let mut options7 = D3D12_FEATURE_DATA_D3D12_OPTIONS7::default();
    if check(&device, D3D12_FEATURE_D3D12_OPTIONS7, &mut options7) {
        out.mesh_shaders = Some(options7.MeshShaderTier != D3D12_MESH_SHADER_TIER_NOT_SUPPORTED);
    }
    let mut options16 = D3D12_FEATURE_DATA_D3D12_OPTIONS16::default();
    if check(&device, D3D12_FEATURE_D3D12_OPTIONS16, &mut options16) {
        out.upload_heaps = Some(options16.GPUUploadHeapSupported.as_bool());
    }
    for model in SHADER_MODELS.rev() {
        let mut data = D3D12_FEATURE_DATA_SHADER_MODEL {
            HighestShaderModel: D3D_SHADER_MODEL(model),
        };
        if check(&device, D3D12_FEATURE_SHADER_MODEL, &mut data) {
            let m = data.HighestShaderModel.0;
            out.shader_model = Some(format!("{}.{}", m >> 4, m & 0xf));
            break;
        }
    }
    out
}

fn main_device() -> Option<ID3D12Device> {
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let mut best: Option<(usize, IDXGIAdapter1)> = None;
        let mut i = 0;
        while let Ok(adapter) = factory.EnumAdapters1(i) {
            i += 1;
            let Ok(desc) = adapter.GetDesc1() else {
                continue;
            };
            if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            if best
                .as_ref()
                .is_none_or(|(memory, _)| desc.DedicatedVideoMemory > *memory)
            {
                best = Some((desc.DedicatedVideoMemory, adapter));
            }
        }
        let (_, adapter) = best?;
        let mut device: Option<ID3D12Device> = None;
        D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut device).ok()?;
        device
    }
}

fn check<T>(device: &ID3D12Device, feature: D3D12_FEATURE, data: &mut T) -> bool {
    unsafe {
        device
            .CheckFeatureSupport(
                feature,
                (data as *mut T).cast(),
                std::mem::size_of::<T>() as u32,
            )
            .is_ok()
    }
}

pub(super) fn hdr_on() -> Option<bool> {
    use ::windows::core::Interface;
    use ::windows::Win32::Graphics::Dxgi::Common::DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020;
    use ::windows::Win32::Graphics::Dxgi::IDXGIOutput6;
    unsafe {
        let factory = CreateDXGIFactory1::<IDXGIFactory1>().ok()?;
        let mut i = 0;
        while let Ok(adapter) = factory.EnumAdapters1(i) {
            i += 1;
            let mut j = 0;
            while let Ok(output) = adapter.EnumOutputs(j) {
                j += 1;
                let Ok(output) = output.cast::<IDXGIOutput6>() else {
                    continue;
                };
                let Ok(desc) = output.GetDesc1() else {
                    continue;
                };
                let at = desc.DesktopCoordinates;
                if desc.AttachedToDesktop.as_bool() && at.left == 0 && at.top == 0 {
                    return Some(desc.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020);
                }
            }
        }
        None
    }
}

pub(super) fn cards() -> Vec<super::Card> {
    let mut out = Vec::new();
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else {
            return out;
        };
        let mut i = 0;
        while let Ok(adapter) = factory.EnumAdapters1(i) {
            i += 1;
            let Ok(desc) = adapter.GetDesc1() else {
                continue;
            };
            if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let end = desc
                .Description
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(desc.Description.len());
            let name = String::from_utf16_lossy(&desc.Description[..end])
                .trim()
                .to_owned();
            if name.is_empty() {
                continue;
            }
            out.push(super::Card {
                name,
                vendor_id: desc.VendorId,
                memory: desc.DedicatedVideoMemory as u64,
            });
        }
    }
    out
}
