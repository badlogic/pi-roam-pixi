//! His ears on Windows: the microphone, through the part of Windows made for speaking with somebody over loudspeakers. It opens
//! microphone and speaker by itself and takes out of the one what the other plays, his own voice and everybody's music. Every
//! Windows since 7 has it, whatever the driver can do.
//!
//! It gives nothing at all while nothing plays, so silence is played as long as he listens.
//!
//! It has a thread of its own, which ends with it; then the microphone is closed at the system and its sign goes out.

use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{E_ACCESSDENIED, E_POINTER, PROPERTYKEY};
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::DxMediaObjects::{DMO_MEDIA_TYPE, DMO_OUTPUT_DATA_BUFFER, DMO_OUTPUT_DATA_BUFFERF_INCOMPLETE, IMediaBuffer, IMediaBuffer_Impl, IMediaObject};
use windows::Win32::Media::MediaFoundation::{CWMAudioAEC, FORMAT_WaveFormatEx, MEDIASUBTYPE_PCM, MEDIATYPE_Audio};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CLSCTX_ALL, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize};
use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::core::{GUID, Interface, PCWSTR, Result, implement, w};

use crate::sound::Mic;
use crate::wire;

/// What the plugin takes: 16 bit samples of one channel, so many a second.
const RATE: u32 = 16_000;
/// The bytes of a piece, at least and at most: 20 and 40 ms.
const PIECE: usize = 640;
const MOST: usize = 1280;
/// How often it looks for new samples, and whether somebody chose another device.
const LOOK: Duration = Duration::from_millis(20);
const DEVICES: Duration = Duration::from_secs(1);
/// A microphone that gives nothing for so long is gone, whatever it says.
const DEAD: Duration = Duration::from_secs(3);

/// The microphone, open or on its way to it.
pub struct Ear {
    /// Whether what it hears may still go to the plugin. Held while a piece is written, so that nothing comes after `close`.
    wanted: Arc<Mutex<bool>>,
    state: Arc<AtomicU8>,
}

const STATES: [Mic; 4] = [Mic::Closed, Mic::Open, Mic::Denied, Mic::Missing];

fn number(mic: Mic) -> u8 {
    STATES.iter().position(|state| *state == mic).unwrap_or(0) as u8
}

impl Ear {
    pub fn open() -> Ear {
        let ear = Ear { wanted: Arc::new(Mutex::new(true)), state: Arc::new(AtomicU8::new(number(Mic::Closed))) };
        let (wanted, state) = (ear.wanted.clone(), ear.state.clone());
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            hears(&wanted, &state);
            state.store(number(Mic::Closed), Ordering::Relaxed);
            unsafe { CoUninitialize() };
        });
        ear
    }

    /// Nothing it hears goes anywhere from now on; the microphone is closed a moment later, as `mic` says then.
    pub fn close(&self) {
        *self.wanted.lock().unwrap() = false;
    }

    pub fn is_wanted(&self) -> bool {
        *self.wanted.lock().unwrap()
    }

    pub fn mic(&self) -> Mic {
        STATES[self.state.load(Ordering::Relaxed) as usize]
    }
}

/// Listens until nobody wants it any more, with one microphone after the other.
fn hears(wanted: &Mutex<bool>, state: &AtomicU8) {
    let is_wanted = || *wanted.lock().unwrap();
    while is_wanted() {
        let ended = Canceller::open().and_then(|canceller| {
            state.store(number(Mic::Open), Ordering::Relaxed);
            canceller.listen(wanted)
        });
        let Err(why) = ended else { continue };
        let mic = if why.code() == E_ACCESSDENIED || is_refused() { Mic::Denied } else { Mic::Missing };
        if state.swap(number(mic), Ordering::Relaxed) != number(mic) {
            eprintln!("the microphone can't be opened: {why}");
        }
        // Somebody may plug one in, or allow it.
        let again = Instant::now() + DEVICES;
        while is_wanted() && Instant::now() < again {
            std::thread::sleep(LOOK);
        }
    }
}

/// The settings of Windows' echo canceller, which its headers name `MFPKEY_WMAAECMA_…`.
const fn setting(number: u32) -> PROPERTYKEY {
    PROPERTYKEY { fmtid: GUID::from_u128(0x6f52c567_0360_4bd2_9617_ccbf1421c939), pid: number }
}
const SYSTEM_MODE: PROPERTYKEY = setting(2);
const DEVICE_INDEXES: PROPERTYKEY = setting(4);
const FEATURE_MODE: PROPERTYKEY = setting(5);
const NOISE_SUPPRESSION: PROPERTYKEY = setting(8);
/// One microphone, its echo taken out; and one without a speaker there could be an echo of.
const WITH_ECHO: i32 = 0;
const WITHOUT: i32 = 5;

/// Microphone and speaker, open.
struct Canceller {
    object: IMediaObject,
    devices: IMMDeviceEnumerator,
    /// Which of them it uses.
    microphone: String,
    speaker: Option<String>,
    silence: Option<Silence>,
}

impl Canceller {
    fn open() -> Result<Canceller> {
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let microphone = chosen(&devices, eCapture)?;
            let speaker = chosen(&devices, eRender).ok();
            let object: IMediaObject = CoCreateInstance(&CWMAudioAEC, None, CLSCTX_INPROC_SERVER)?;
            let settings: IPropertyStore = object.cast()?;
            settings.SetValue(&SYSTEM_MODE, &PROPVARIANT::from(if speaker.is_some() { WITH_ECHO } else { WITHOUT }))?;
            // By their places in Windows' list; the speaker's in the upper half.
            let place = |flow, id: &str| place(&devices, flow, id);
            let out = speaker.as_deref().map_or(Ok(0), |id| place(eRender, id))?;
            settings.SetValue(&DEVICE_INDEXES, &PROPVARIANT::from(out << 16 | place(eCapture, &microphone)?))?;
            settings.SetValue(&FEATURE_MODE, &PROPVARIANT::from(true))?;
            // Not the harder suppression nor the gain it also has: they made whoever speaks over him less clear, or no clearer.
            settings.SetValue(&NOISE_SUPPRESSION, &PROPVARIANT::from(1))?;
            let mut format =
                WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 1, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
            let kind = DMO_MEDIA_TYPE {
                majortype: MEDIATYPE_Audio,
                subtype: MEDIASUBTYPE_PCM,
                bFixedSizeSamples: true.into(),
                lSampleSize: 2,
                formattype: FORMAT_WaveFormatEx,
                cbFormat: size_of::<WAVEFORMATEX>() as u32,
                pbFormat: (&raw mut format).cast(),
                ..Default::default()
            };
            object.SetOutputType(0, Some(&kind), 0)?;
            let silence = speaker.is_some().then(|| Silence::play(&devices)).transpose()?;
            object.AllocateStreamingResources()?;
            Ok(Canceller { object, devices, microphone, speaker, silence })
        }
    }

    /// Gives the plugin what is heard, until nobody wants it any more or somebody chose another device. An error: it is gone.
    fn listen(&self, wanted: &Mutex<bool>) -> Result<()> {
        let tray: IMediaBuffer = Tray { bytes: [const { AtomicU8::new(0) }; MOST], length: AtomicU32::new(0) }.into();
        let mut out = [DMO_OUTPUT_DATA_BUFFER { pBuffer: std::mem::ManuallyDrop::new(Some(tray.clone())), ..Default::default() }];
        let done = self.fill(&tray, &mut out, wanted);
        // SAFETY: made above and used no more; the crate leaves this to whoever made it.
        unsafe { std::mem::ManuallyDrop::drop(&mut out[0].pBuffer) };
        done
    }

    fn fill(&self, tray: &IMediaBuffer, out: &mut [DMO_OUTPUT_DATA_BUFFER; 1], wanted: &Mutex<bool>) -> Result<()> {
        let mut waiting = Vec::with_capacity(4 * MOST);
        let (mut looked, mut came) = (Instant::now(), Instant::now());
        loop {
            loop {
                let mut status = 0;
                unsafe {
                    tray.SetLength(0)?;
                    out[0].dwStatus = 0;
                    self.object.ProcessOutput(0, out, &mut status)?;
                    let (mut bytes, mut length) = (std::ptr::null_mut(), 0);
                    tray.GetBufferAndLength(Some(&mut bytes), Some(&mut length))?;
                    waiting.extend_from_slice(std::slice::from_raw_parts(bytes, length as usize));
                }
                if out[0].dwStatus & DMO_OUTPUT_DATA_BUFFERF_INCOMPLETE.0 as u32 == 0 {
                    break;
                }
            }
            {
                let wanted = wanted.lock().unwrap();
                if !*wanted {
                    return Ok(());
                }
                while waiting.len() >= PIECE {
                    let piece = waiting.len().min(MOST);
                    wire::heard(&waiting[..piece]);
                    waiting.drain(..piece);
                    came = Instant::now();
                }
            }
            if let Some(silence) = &self.silence {
                silence.go_on()?;
            }
            if came.elapsed() > DEAD {
                return Err(windows::core::Error::new(E_POINTER, "it gives nothing"));
            }
            if looked.elapsed() > DEVICES {
                looked = Instant::now();
                if chosen(&self.devices, eCapture)? != self.microphone || chosen(&self.devices, eRender).ok() != self.speaker {
                    return Ok(());
                }
            }
            std::thread::sleep(LOOK);
        }
    }
}

impl Drop for Canceller {
    fn drop(&mut self) {
        let _ = unsafe { self.object.FreeStreamingResources() };
    }
}

/// Nothing, played on the speaker somebody chose.
struct Silence {
    client: IAudioClient,
    out: IAudioRenderClient,
    /// How many samples it has room for.
    room: u32,
}

impl Silence {
    fn play(devices: &IMMDeviceEnumerator) -> Result<Silence> {
        /// Half a second ahead, in Windows' units of 100 ns: also when this thread is kept waiting it goes on.
        const AHEAD: i64 = 5_000_000;
        unsafe {
            let client: IAudioClient = devices.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
            let format = client.GetMixFormat()?;
            let opened = client.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, AHEAD, 0, format, None);
            CoTaskMemFree(Some(format.cast()));
            opened?;
            let silence = Silence { out: client.GetService()?, room: client.GetBufferSize()?, client };
            silence.go_on()?;
            silence.client.Start()?;
            Ok(silence)
        }
    }

    /// Fills up what was played since.
    fn go_on(&self) -> Result<()> {
        unsafe {
            let free = self.room - self.client.GetCurrentPadding()?;
            if free > 0 {
                self.out.GetBuffer(free)?;
                self.out.ReleaseBuffer(free, AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)?;
            }
            Ok(())
        }
    }
}

/// The id of the microphone or speaker somebody chose.
fn chosen(devices: &IMMDeviceEnumerator, flow: EDataFlow) -> Result<String> {
    unsafe { id(&devices.GetDefaultAudioEndpoint(flow, eConsole)?) }
}

unsafe fn id(device: &IMMDevice) -> Result<String> {
    unsafe {
        let id = device.GetId()?;
        let text = String::from_utf16_lossy(id.as_wide());
        CoTaskMemFree(Some(id.0.cast()));
        Ok(text)
    }
}

/// Its place among those there are.
fn place(devices: &IMMDeviceEnumerator, flow: EDataFlow, wanted: &str) -> Result<i32> {
    unsafe {
        let all = devices.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
        for at in 0..all.GetCount()? {
            if id(&all.Item(at)?)? == wanted {
                return Ok(at as i32);
            }
        }
        Err(windows::core::Error::new(E_POINTER, "it is no longer there"))
    }
}

/// Whether another program has the microphone open: somebody is in a call, or records.
pub fn is_recorded() -> bool {
    let me = std::process::id();
    let look = || -> Result<bool> {
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            // A headset may be chosen for calls alone.
            for role in [eConsole, eCommunications] {
                let Ok(device) = devices.GetDefaultAudioEndpoint(eCapture, role) else { continue };
                let sessions = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)?.GetSessionEnumerator()?;
                for at in 0..sessions.GetCount()? {
                    let session: IAudioSessionControl2 = sessions.GetSession(at)?.cast()?;
                    if session.GetState()? == AudioSessionStateActive && session.GetProcessId().is_ok_and(|pid| pid != me) {
                        return Ok(true);
                    }
                }
            }
            Ok(false)
        }
    };
    unsafe {
        let started = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let recorded = look().unwrap_or(false);
        if started {
            CoUninitialize();
        }
        recorded
    }
}

/// Whether Windows' privacy settings keep the microphone from programs like this one: for the computer, the person, or all
/// programs that are not from the Store.
fn is_refused() -> bool {
    const APPS: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone");
    const DESKTOP: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone\\NonPackaged");
    let refuses = |root: HKEY, key: PCWSTR| {
        let (mut units, mut size) = ([0u16; 16], 32u32);
        let read = unsafe { RegGetValueW(root, key, w!("Value"), RRF_RT_REG_SZ, None, Some(units.as_mut_ptr().cast()), Some(&mut size)) };
        read.is_ok() && String::from_utf16_lossy(&units).starts_with("Deny")
    };
    refuses(HKEY_LOCAL_MACHINE, APPS) || refuses(HKEY_CURRENT_USER, APPS) || refuses(HKEY_CURRENT_USER, DESKTOP)
}

/// Memory for the canceller to write in.
#[implement(IMediaBuffer)]
struct Tray {
    bytes: [AtomicU8; MOST],
    length: AtomicU32,
}

impl IMediaBuffer_Impl for Tray_Impl {
    fn SetLength(&self, length: u32) -> Result<()> {
        self.length.store(length.min(MOST as u32), Ordering::Relaxed);
        Ok(())
    }

    fn GetMaxLength(&self) -> Result<u32> {
        Ok(MOST as u32)
    }

    fn GetBufferAndLength(&self, bytes: *mut *mut u8, length: *mut u32) -> Result<()> {
        // SAFETY: the caller asks for either, and says so with a null for the other.
        unsafe {
            if !bytes.is_null() {
                *bytes = self.bytes.as_ptr().cast_mut().cast();
            }
            if !length.is_null() {
                *length = self.length.load(Ordering::Relaxed);
            }
        }
        Ok(())
    }
}
