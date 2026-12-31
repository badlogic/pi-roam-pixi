//! Draws him with Metal, straight into his window's layer: on a Mac that costs the processor a small part of what `paint.rs`
//! does. The light, the grain and the shadows are the same as there; whoever changes one changes the other.

use std::cell::{Cell, RefCell};
use std::ptr::NonNull;

use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::ProtocolObject;
use objc2_core_foundation::CGSize;
use objc2_foundation::NSString;
use objc2_metal::{
    MTLBlendFactor, MTLBuffer, MTLClearColor, MTLCommandBuffer, MTLCommandEncoder, MTLCommandQueue, MTLCompareFunction, MTLCreateSystemDefaultDevice, MTLDepthStencilDescriptor, MTLDepthStencilState,
    MTLDevice, MTLIndexType, MTLLibrary, MTLLoadAction, MTLPixelFormat, MTLPrimitiveType, MTLRenderCommandEncoder, MTLRenderPassDescriptor, MTLRenderPipelineDescriptor, MTLRenderPipelineState,
    MTLResourceOptions, MTLStorageMode, MTLStoreAction, MTLTexture, MTLTextureDescriptor, MTLTextureType, MTLTextureUsage,
};
use objc2_quartz_core::{CAMetalDrawable, CAMetalLayer};

use crate::clay::{Clay, Corner, Shadow};
use crate::form::CANVAS;
use crate::grain::grain;

const SHADER: &str = r#"
#include <metal_stdlib>
using namespace metal;
struct Corner { packed_float3 at, normal, on, colour; float sky, key, gloss; };
struct Place { float4 at [[position]]; float3 normal, on, colour, light; };

vertex Place corners(uint i [[vertex_id]], const device Corner *all [[buffer(0)]], constant float &canvas [[buffer(1)]]) {
  Corner c = all[i];
  Place out;
  // Near is from 2300 to 3100 units before the camera.
  out.at = float4(c.at.x / canvas * 2 - 1, 1 - c.at.y / canvas * 2, clamp((-c.at.z - 1900) / 1600, 0.0, 1.0), 1);
  out.normal = c.normal; out.on = c.on; out.colour = c.colour; out.light = float3(c.sky, c.key, c.gloss);
  return out;
}

fragment float4 light(Place in [[stage_in]], const device float2 *grain [[buffer(2)]]) {
  float3 n = normalize(in.normal);
  float sky = in.light.x, gloss = in.light.z;
  float3 s = abs(cross(dfdx(in.on), dfdy(in.on)));
  int2 uv = s.z >= s.x && s.z >= s.y ? int2(0, 1) : s.y >= s.x ? int2(0, 2) : int2(2, 1);
  uint2 at = uint2(float2(in.on[uv.x], in.on[uv.y]) * (128.0 / 380.0) + 65536.0) & 127;
  float2 lean = grain[at.y * 128 + at.x] * gloss;
  n[uv.x] -= lean.x;
  n[uv.y] -= lean.y;
  n.z = max(n.z, 0.02);
  n = normalize(n);
  float key = max((dot(n, float3(-0.436, 0.645, 0.627)) + 0.22) / 1.22, 0.0) * in.light.y;
  float high = n.y * 0.5 + 0.5;
  float3 room = mix(float3(0.30, 0.255, 0.235), float3(0.52, 0.535, 0.56), high);
  float3 li = float3(1, 0.955, 0.89) * key * 0.92 + room * sky;
  float deeper = 0.28 * (1 - min(li.y, 1.0));
  float a = max(dot(n, float3(-0.250, 0.405, 0.880)), 0.0);
  a *= a; a *= a; a *= a; a *= a;
  float spot = (a * 0.075 + a * a * a * a * a * 0.13) * gloss * mix(0.3, 1.0, key) * sky;
  float r = 1 - max(dot(n, float3(-0.015, 0.085, 0.996)), 0.0);
  float rim = r * r * r * r * 0.16 * sky * (n.y * 0.5 + 0.7);
  float3 missing = 1 - in.colour;
  float3 c = in.colour * (1 - deeper * missing * (1 + missing * 0.5)) * li + float3(1, 0.97, 0.93) * (spot + rim);
  return float4(pow(saturate(c), 1 / 2.2), 1);
}

struct Shadow { packed_float2 at, size; float dark; };
struct Shade { float4 at [[position]]; float2 on; float dark [[flat]]; };

vertex Shade ground(uint i [[vertex_id]], uint which [[instance_id]], const device Shadow *all [[buffer(0)]], constant float &canvas [[buffer(1)]]) {
  Shadow s = all[which];
  float2 on = float2(i & 1 ? 1 : -1, i & 2 ? 1 : -1);
  float2 at = s.at + on * s.size;
  return { float4(at.x / canvas * 2 - 1, 1 - at.y / canvas * 2, 1, 1), on, s.dark };
}

fragment float4 shade(Shade in [[stage_in]]) {
  float k = max(1 - dot(in.on, in.on), 0.0);
  float a = in.dark * k * k;
  return float4(float3(0.05, 0.03, 0.04) * a, a);
}
"#;

type Kept<T> = Retained<ProtocolObject<T>>;

/// How many pictures may be on their way: each has memory of its own for its corners.
const TURNS: usize = 3;

pub struct Metal {
    pub layer: Retained<CAMetalLayer>,
    device: Kept<dyn MTLDevice>,
    queue: Kept<dyn MTLCommandQueue>,
    clay: Kept<dyn MTLRenderPipelineState>,
    ground: Kept<dyn MTLRenderPipelineState>,
    nearest: Kept<dyn MTLDepthStencilState>,
    grain: Kept<dyn MTLBuffer>,
    /// Corners, their order and the shadows, for one picture after the other.
    turns: RefCell<[[Option<Kept<dyn MTLBuffer>>; 3]; TURNS]>,
    turn: Cell<usize>,
    /// Four samples to a pixel, and how near each is. They live on the card's tiles alone and take no memory.
    samples: Kept<dyn MTLTexture>,
    depth: Kept<dyn MTLTexture>,
}

impl Metal {
    /// For a canvas `scale` pixels to each of his own points.
    pub fn new(scale: f32) -> Result<Metal, String> {
        let device = MTLCreateSystemDefaultDevice().ok_or("this Mac has no graphics card Metal can use")?;
        let library = device.newLibraryWithSource_options_error(&NSString::from_str(SHADER), None).map_err(|e| e.localizedDescription().to_string())?;
        let pipeline = |corners: &str, colour: &str, over: bool| {
            let about = MTLRenderPipelineDescriptor::new();
            about.setVertexFunction(library.newFunctionWithName(&NSString::from_str(corners)).as_deref());
            about.setFragmentFunction(library.newFunctionWithName(&NSString::from_str(colour)).as_deref());
            about.setRasterSampleCount(4);
            let target = unsafe { about.colorAttachments().objectAtIndexedSubscript(0) };
            target.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
            if over {
                target.setBlendingEnabled(true);
                for set in [objc2_metal::MTLRenderPipelineColorAttachmentDescriptor::setDestinationRGBBlendFactor, objc2_metal::MTLRenderPipelineColorAttachmentDescriptor::setDestinationAlphaBlendFactor] {
                    set(&target, MTLBlendFactor::OneMinusSourceAlpha);
                }
            }
            about.setDepthAttachmentPixelFormat(MTLPixelFormat::Depth32Float);
            device.newRenderPipelineStateWithDescriptor_error(&about).map_err(|e| e.localizedDescription().to_string())
        };
        let near = MTLDepthStencilDescriptor::new();
        near.setDepthCompareFunction(MTLCompareFunction::Less);
        near.setDepthWriteEnabled(true);
        let nearest = device.newDepthStencilStateWithDescriptor(&near).ok_or("no depth")?;
        let layer = CAMetalLayer::new();
        layer.setDevice(Some(&device));
        layer.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
        layer.setOpaque(false);
        layer.setMaximumDrawableCount(2);
        layer.setDisplaySyncEnabled(false);
        let (samples, depth) = targets(&device, scale)?;
        let metal = Metal {
            clay: pipeline("corners", "light", false)?,
            ground: pipeline("ground", "shade", true)?,
            grain: filled(&device, None, &grain()).ok_or("no memory")?,
            queue: device.newCommandQueue().ok_or("no queue")?,
            turns: RefCell::default(),
            turn: Cell::new(0),
            layer,
            nearest,
            samples,
            depth,
            device,
        };
        metal.size(scale, scale);
        Ok(metal)
    }

    /// `scale` pixels to each of his own points from now on, `dense` to one of the display's: he went to another display, or is
    /// another size.
    pub fn rescale(&mut self, scale: f32, dense: f32) {
        if let Ok((samples, depth)) = targets(&self.device, scale) {
            (self.samples, self.depth) = (samples, depth);
            self.size(scale, dense);
        }
    }

    fn size(&self, scale: f32, dense: f32) {
        let side = f64::from(side(scale) as u32);
        self.layer.setContentsScale(f64::from(dense));
        self.layer.setDrawableSize(CGSize::new(side, side));
    }

    pub fn paint(&self, clay: &Clay) {
        // What Metal hands out for a picture goes with it.
        autoreleasepool(|_| self.painted(clay));
    }

    /// Paints; none when the system gave no place to paint on.
    fn painted(&self, clay: &Clay) -> Option<()> {
        let drawable = self.layer.nextDrawable()?;
        let commands = self.queue.commandBuffer()?;
        let turn = self.turn.replace((self.turn.get() + 1) % TURNS);
        let mut turns = self.turns.borrow_mut();
        let [corners, order, shadows] = &mut turns[turn];
        *corners = filled::<Corner>(&self.device, corners.take(), &clay.corners);
        *order = filled::<u16>(&self.device, order.take(), &clay.order);
        *shadows = filled::<Shadow>(&self.device, shadows.take(), &clay.shadows);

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
        let encoder = commands.renderCommandEncoderWithDescriptor(&pass)?;
        unsafe {
            encoder.setVertexBytes_length_atIndex(NonNull::from(&CANVAS).cast(), size_of::<f32>(), 1);
            encoder.setFragmentBuffer_offset_atIndex(Some(&self.grain), 0, 2);
            if let Some(shadows) = shadows {
                encoder.setRenderPipelineState(&self.ground);
                encoder.setVertexBuffer_offset_atIndex(Some(shadows), 0, 0);
                encoder.drawPrimitives_vertexStart_vertexCount_instanceCount(MTLPrimitiveType::TriangleStrip, 0, 4, clay.shadows.len());
            }
            if let (Some(corners), Some(order)) = (corners, order) {
                encoder.setRenderPipelineState(&self.clay);
                encoder.setDepthStencilState(Some(&self.nearest));
                encoder.setVertexBuffer_offset_atIndex(Some(corners), 0, 0);
                encoder.drawIndexedPrimitives_indexCount_indexType_indexBuffer_indexBufferOffset(MTLPrimitiveType::Triangle, clay.order.len(), MTLIndexType::UInt16, order, 0);
            }
        }
        encoder.endEncoding();
        commands.presentDrawable(ProtocolObject::from_ref(&*drawable));
        commands.commit();
        Some(())
    }
}

fn side(scale: f32) -> usize {
    (CANVAS * scale).ceil() as usize
}

/// `data` in the card's reach, in `buffer` where it is large enough; none for no data.
fn filled<T: Copy>(device: &ProtocolObject<dyn MTLDevice>, buffer: Option<Kept<dyn MTLBuffer>>, data: &[T]) -> Option<Kept<dyn MTLBuffer>> {
    let size = size_of_val(data);
    if size == 0 {
        return None;
    }
    let buffer = match buffer {
        Some(buffer) if buffer.length() >= size => buffer,
        _ => device.newBufferWithLength_options(size + size / 4, MTLResourceOptions::StorageModeShared)?,
    };
    // Shared memory of at least `size` bytes that no picture on its way reads any more: `TURNS` of them take turns.
    unsafe { std::ptr::copy_nonoverlapping(data.as_ptr().cast::<u8>(), buffer.contents().as_ptr().cast::<u8>(), size) };
    Some(buffer)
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
