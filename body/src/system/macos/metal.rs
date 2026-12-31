//! Draws him with Metal, straight into his window's layer: a frame costs the processor a thirtieth of what `paint.rs` does.
//! The light and the grain are the same as there; whoever changes one changes the other.

use std::ptr::NonNull;

use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::ProtocolObject;
use objc2_core_foundation::CGSize;
use objc2_foundation::NSString;
use objc2_metal::{
    MTLBuffer, MTLClearColor, MTLCommandBuffer, MTLCommandEncoder, MTLCommandQueue, MTLCompareFunction, MTLCreateSystemDefaultDevice, MTLDepthStencilDescriptor, MTLDepthStencilState, MTLDevice,
    MTLIndexType, MTLLibrary, MTLLoadAction, MTLPixelFormat, MTLPrimitiveType, MTLRenderCommandEncoder, MTLRenderPassDescriptor, MTLRenderPipelineDescriptor, MTLRenderPipelineState,
    MTLResourceOptions, MTLStorageMode, MTLStoreAction, MTLTexture, MTLTextureDescriptor, MTLTextureType, MTLTextureUsage,
};
use objc2_quartz_core::{CAMetalDrawable, CAMetalLayer};

use crate::mesh::{Corner, grain};
use crate::paint::normals_of;
use crate::pose::{CANVAS, Part, meshes};

const SHADER: &str = r#"
#include <metal_stdlib>
using namespace metal;
struct Corner { packed_float3 at, normal; };
// turn[0].w: how deep the grain is; colour.w: the shine.
struct Part { float4 turn[4], normals[3], colour; };
struct Place { float4 at [[position]]; float3 normal, on; };

vertex Place corners(uint i [[vertex_id]], const device Corner *all [[buffer(0)]], constant Part &part [[buffer(1)]], constant float &canvas [[buffer(2)]]) {
  float3 a = all[i].at;
  float3 w = part.turn[0].xyz * a.x + part.turn[1].xyz * a.y + part.turn[2].xyz * a.z + part.turn[3].xyz;
  Place out;
  out.at = float4(w.x / canvas * 2 - 1, 1 - w.y / canvas * 2, 0.5 - w.z / (canvas * 2), 1);
  out.normal = all[i].normal;
  out.on = a;
  return out;
}

fragment float4 light(Place in [[stage_in]], constant Part &part [[buffer(1)]], const device float2 *grain [[buffer(3)]]) {
  float3 n = in.normal;
  float deep = part.turn[0].w * 0.16;
  if (deep > 0) {
    float3 s = abs(n);
    int2 uv = s.z >= s.x && s.z >= s.y ? int2(0, 1) : s.y >= s.x ? int2(0, 2) : int2(2, 1);
    uint2 at = uint2(float2(in.on[uv.x], in.on[uv.y]) * (64.0 / 3.0) + 4096.0) & 63;
    float2 lean = grain[at.y * 64 + at.x];
    n[uv.x] -= lean.x * deep;
    n[uv.y] -= lean.y * deep;
  }
  n = normalize(part.normals[0].xyz * n.x + part.normals[1].xyz * n.y + part.normals[2].xyz * n.z);
  float soft = max(dot(n, float3(-0.42, -0.68, 0.60)) * 0.6 + 0.4, 0.0);
  float bright = 0.50 + 0.05 * (1 - n.y) + 0.50 * soft;
  float spot = pow(max(dot(n, float3(-0.235, -0.380, 0.895)), 0.0), 16) * part.colour.w * 0.5;
  float3 tint = 1 - float3(0.03, 0.07, 0.05) * (1 - min(soft, 1.0));
  return float4(saturate(part.colour.xyz * bright * tint + spot), 1);
}
"#;

type Kept<T> = Retained<ProtocolObject<T>>;

/// A shape on the graphics card: its corners, their order, and how many of those.
struct Solid {
    corners: Kept<dyn MTLBuffer>,
    order: Kept<dyn MTLBuffer>,
    count: usize,
}

pub struct Metal {
    pub layer: Retained<CAMetalLayer>,
    device: Kept<dyn MTLDevice>,
    queue: Kept<dyn MTLCommandQueue>,
    pipeline: Kept<dyn MTLRenderPipelineState>,
    nearest: Kept<dyn MTLDepthStencilState>,
    solids: Vec<Solid>,
    grain: Kept<dyn MTLBuffer>,
    /// Four samples to a pixel, and how near each is. They live on the card's tiles alone and take no memory.
    samples: Kept<dyn MTLTexture>,
    depth: Kept<dyn MTLTexture>,
}

impl Metal {
    /// For a canvas `scale` pixels to each of his own points.
    pub fn new(scale: f32) -> Result<Metal, String> {
        let device = MTLCreateSystemDefaultDevice().ok_or("this Mac has no graphics card Metal can use")?;
        let library = device.newLibraryWithSource_options_error(&NSString::from_str(SHADER), None).map_err(|e| e.localizedDescription().to_string())?;
        let about = MTLRenderPipelineDescriptor::new();
        about.setVertexFunction(library.newFunctionWithName(&NSString::from_str("corners")).as_deref());
        about.setFragmentFunction(library.newFunctionWithName(&NSString::from_str("light")).as_deref());
        about.setRasterSampleCount(4);
        unsafe { about.colorAttachments().objectAtIndexedSubscript(0) }.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
        about.setDepthAttachmentPixelFormat(MTLPixelFormat::Depth32Float);
        let pipeline = device.newRenderPipelineStateWithDescriptor_error(&about).map_err(|e| e.localizedDescription().to_string())?;
        let near = MTLDepthStencilDescriptor::new();
        near.setDepthCompareFunction(MTLCompareFunction::Less);
        near.setDepthWriteEnabled(true);
        let nearest = device.newDepthStencilStateWithDescriptor(&near).ok_or("no depth")?;

        let solids = meshes().into_iter().map(|mesh| {
            let flat = |c: &Corner| [c.at, c.normal].concat();
            Solid { corners: buffer(&device, &mesh.corners.iter().flat_map(flat).collect::<Vec<f32>>()), order: buffer(&device, &mesh.order), count: mesh.order.len() }
        });
        let layer = CAMetalLayer::new();
        layer.setDevice(Some(&device));
        layer.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
        layer.setOpaque(false);
        layer.setMaximumDrawableCount(2);
        layer.setDisplaySyncEnabled(false);
        let (samples, depth) = targets(&device, scale)?;
        let metal =
            Metal { solids: solids.collect(), grain: buffer(&device, &grain()), queue: device.newCommandQueue().ok_or("no queue")?, layer, pipeline, nearest, samples, depth, device };
        metal.size(scale);
        Ok(metal)
    }

    /// Another scale: he went to another display.
    pub fn rescale(&mut self, scale: f32) {
        if let Ok((samples, depth)) = targets(&self.device, scale) {
            (self.samples, self.depth) = (samples, depth);
            self.size(scale);
        }
    }

    fn size(&self, scale: f32) {
        let side = f64::from(side(scale) as u32);
        self.layer.setContentsScale(f64::from(scale));
        self.layer.setDrawableSize(CGSize::new(side, side));
    }

    pub fn paint(&self, parts: &[Part]) {
        // What Metal hands out for a frame goes with it.
        autoreleasepool(|_| {
            let Some(drawable) = self.layer.nextDrawable() else { return };
            let Some(commands) = self.queue.commandBuffer() else { return };
            let pass = MTLRenderPassDescriptor::new();
            let colour = unsafe { pass.colorAttachments().objectAtIndexedSubscript(0) };
            colour.setTexture(Some(&self.samples));
            colour.setResolveTexture(Some(&drawable.texture()));
            colour.setLoadAction(MTLLoadAction::Clear);
            colour.setClearColor(MTLClearColor { red: 0.0, green: 0.0, blue: 0.0, alpha: 0.0 });
            colour.setStoreAction(MTLStoreAction::MultisampleResolve);
            let depth = pass.depthAttachment();
            depth.setTexture(Some(&self.depth));
            depth.setLoadAction(MTLLoadAction::Clear);
            depth.setClearDepth(1.0);
            depth.setStoreAction(MTLStoreAction::DontCare);
            let Some(encoder) = commands.renderCommandEncoderWithDescriptor(&pass) else { return };
            encoder.setRenderPipelineState(&self.pipeline);
            encoder.setDepthStencilState(Some(&self.nearest));
            unsafe {
                encoder.setVertexBytes_length_atIndex(NonNull::from(&CANVAS).cast(), size_of::<f32>(), 2);
                encoder.setFragmentBuffer_offset_atIndex(Some(&self.grain), 0, 3);
            }
            for part in parts {
                let solid = &self.solids[part.shape as usize];
                let data = packed(part);
                unsafe {
                    encoder.setVertexBytes_length_atIndex(NonNull::from(&data).cast(), size_of_val(&data), 1);
                    encoder.setFragmentBytes_length_atIndex(NonNull::from(&data).cast(), size_of_val(&data), 1);
                    encoder.setVertexBuffer_offset_atIndex(Some(&solid.corners), 0, 0);
                    encoder.drawIndexedPrimitives_indexCount_indexType_indexBuffer_indexBufferOffset(MTLPrimitiveType::Triangle, solid.count, MTLIndexType::UInt16, &solid.order, 0);
                }
            }
            encoder.endEncoding();
            commands.presentDrawable(ProtocolObject::from_ref(&*drawable));
            commands.commit();
        });
    }
}

/// A part as the shader reads it.
fn packed(part: &Part) -> [[f32; 4]; 8] {
    let [x, y, z, at] = part.turn.0;
    let [nx, ny, nz] = normals_of(part);
    let row = |[a, b, c]: [f32; 3], d: f32| [a, b, c, d];
    [row(x, part.grain), row(y, 0.0), row(z, 0.0), row(at, 0.0), row(nx, 0.0), row(ny, 0.0), row(nz, 0.0), row(part.colour, part.shine)]
}

fn side(scale: f32) -> usize {
    (CANVAS * scale).ceil() as usize
}

fn buffer<T: Copy>(device: &ProtocolObject<dyn MTLDevice>, data: &[T]) -> Kept<dyn MTLBuffer> {
    let bytes = NonNull::from(data).cast();
    unsafe { device.newBufferWithBytes_length_options(bytes, size_of_val(data), MTLResourceOptions::StorageModeShared) }.expect("memory for a few hundred kilobytes")
}

fn targets(device: &ProtocolObject<dyn MTLDevice>, scale: f32) -> Result<(Kept<dyn MTLTexture>, Kept<dyn MTLTexture>), String> {
    let texture = |format| {
        let about = unsafe { MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(format, side(scale), side(scale), false) };
        about.setTextureType(MTLTextureType::Type2DMultisample);
        unsafe { about.setSampleCount(4) };
        about.setUsage(MTLTextureUsage::RenderTarget);
        about.setStorageMode(if device.hasUnifiedMemory() { MTLStorageMode::Memoryless } else { MTLStorageMode::Private });
        device.newTextureWithDescriptor(&about).ok_or("no texture".to_string())
    };
    Ok((texture(MTLPixelFormat::BGRA8Unorm)?, texture(MTLPixelFormat::Depth32Float)?))
}
