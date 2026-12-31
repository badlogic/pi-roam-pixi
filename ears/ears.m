// Pixi.app: his ears on a Mac, and his voice while they are open. A program of its own, so that macOS asks for the microphone in
// his name, and so small and seldom changed that it asks only once: it is signed ad hoc, and any other build is a stranger to macOS.
//
// His body starts it (`body/src/system/macos/ears.rs`) and talks to it in frames as in `docs/protocol.md`: length, kind, id, body.
//   in:   6 voice (id: its rate; 16 bit samples), 2 order (id: HUSH, OPEN or CLOSE)
//   out:  7 what the microphone hears (16 kHz, 16 bit), 5 news (id: a state of the microphone), 8 heard of his voice (id: samples so far)
// What plays goes through the same unit of the system that hears (voice processing), so that it takes his own voice out of what the
// microphone hears. Closed, that unit is gone and the microphone with it; his voice goes on through a plain one. It decides nothing,
// stores nothing, and ends with its input.

#import <AVFoundation/AVFoundation.h>
#import <AudioToolbox/AudioToolbox.h>
#import <CoreAudio/CoreAudio.h>

enum { ORDER = 2, NEWS = 5, VOICE = 6, HEARD = 7, PLAYED = 8 };
enum { HUSH = 0, OPEN = 1, CLOSE = 2 };
enum { CLOSED = 0, ASKS = 1, OPENED = 2, DENIED = 3, MISSING = 4 };

/// Both ways through the unit.
static const double RATE = 48000;
static const double HEARD_RATE = 16000;
/// How often what was heard goes out, and how often is looked whether another device was chosen, in nanoseconds.
static const uint64_t SENDS = 20 * NSEC_PER_MSEC;
static const uint64_t LOOKS = 1 * NSEC_PER_SEC;
/// Room for what comes between: half a second heard, a minute and a half said.
#define HEARD_ROOM (1 << 15)
#define SAID_ROOM (1 << 22)

/// One writes, one reads, neither waits: the system's sound thread must not.
typedef struct {
	float *samples;
	uint32_t room;
	_Atomic uint64_t put, taken;
} Ring;

static float heardRoom[HEARD_ROOM], saidRoom[SAID_ROOM];
static Ring heard = {heardRoom, HEARD_ROOM, 0, 0}, said = {saidRoom, SAID_ROOM, 0, 0};
/// What was put up to here is not played any more.
static _Atomic uint64_t hushed;
/// Samples of his voice as they came, and as many of the unit's.
static uint64_t came, cameAt, told;

static AudioUnit unit;
static BOOL listens, wants;
static uint32_t state = CLOSED;
static AudioDeviceID devices[2];
static AudioConverterRef down, up;
static uint32_t upRate;
static dispatch_queue_t work;

static void put(Ring *ring, const float *from, uint32_t count) {
	uint64_t at = ring->put;
	if (at - ring->taken + count > ring->room) return;
	for (uint32_t i = 0; i < count; i++) ring->samples[(at + i) % ring->room] = from[i];
	ring->put = at + count;
}

static void put_all(const void *bytes, size_t length) {
	for (size_t at = 0; at < length;) {
		ssize_t written = write(STDOUT_FILENO, (const char *)bytes + at, length - at);
		// Nobody wants to hear any more.
		if (written <= 0) exit(0);
		at += written;
	}
}

/// Only on `work`.
static void tell(uint8_t kind, uint32_t id, const void *body, uint32_t length) {
	uint8_t head[9];
	uint32_t rest = length + 5;
	memcpy(head, &rest, 4);
	head[4] = kind;
	memcpy(head + 5, &id, 4);
	put_all(head, 9);
	put_all(body, length);
}

static void become(uint32_t now) {
	if (state == now) return;
	state = now;
	tell(NEWS, now, NULL, 0);
}

static AudioStreamBasicDescription format(double rate, BOOL whole) {
	UInt32 size = whole ? 2 : 4;
	return (AudioStreamBasicDescription){
		.mSampleRate = rate, .mFormatID = kAudioFormatLinearPCM,
		.mFormatFlags = (whole ? kAudioFormatFlagIsSignedInteger : kAudioFormatFlagIsFloat) | kAudioFormatFlagIsPacked,
		.mBytesPerPacket = size, .mFramesPerPacket = 1, .mBytesPerFrame = size, .mChannelsPerFrame = 1, .mBitsPerChannel = size * 8,
	};
}

/// The system wants the next of his voice.
static OSStatus plays(void *user, AudioUnitRenderActionFlags *flags, const AudioTimeStamp *time, UInt32 bus, UInt32 count, AudioBufferList *out) {
	float *to = out->mBuffers[0].mData;
	uint64_t at = said.taken, end = said.put, skip = hushed;
	if (at < skip) at = skip;
	uint32_t given = (uint32_t)MIN((uint64_t)count, end - at);
	for (uint32_t i = 0; i < given; i++) to[i] = said.samples[(at + i) % said.room];
	memset(to + given, 0, (count - given) * sizeof(float));
	said.taken = at + given;
	if (given == 0) *flags |= kAudioUnitRenderAction_OutputIsSilence;
	return noErr;
}

/// The system has more of what the microphone hears.
static OSStatus hears(void *user, AudioUnitRenderActionFlags *flags, const AudioTimeStamp *time, UInt32 bus, UInt32 count, AudioBufferList *none) {
	static float samples[8192];
	if (count > 8192) return noErr;
	AudioBufferList list = {1, {{1, count * sizeof(float), samples}}};
	OSStatus error = AudioUnitRender(unit, flags, time, bus, count, &list);
	if (error == noErr) put(&heard, samples, count);
	return error;
}

typedef struct { const void *data; UInt32 left, size; } Source;

static OSStatus feeds(AudioConverterRef converter, UInt32 *count, AudioBufferList *to, AudioStreamPacketDescription **none, void *user) {
	Source *source = user;
	// What is there now is all for now; the converter keeps what it still needs.
	if (source->left == 0) { *count = 0; return -1; }
	*count = MIN(*count, source->left);
	to->mBuffers[0] = (AudioBuffer){1, *count * source->size, (void *)source->data};
	source->data = (const char *)source->data + *count * source->size;
	source->left -= *count;
	return noErr;
}

static AudioDeviceID chosen(BOOL microphone) {
	AudioObjectPropertyAddress address = {microphone ? kAudioHardwarePropertyDefaultInputDevice : kAudioHardwarePropertyDefaultOutputDevice, kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyElementMain};
	AudioDeviceID device = kAudioObjectUnknown;
	UInt32 size = sizeof device;
	AudioObjectGetPropertyData(kAudioObjectSystemObject, &address, 0, NULL, &size, &device);
	return device;
}

static void end_unit(void) {
	if (unit == NULL) return;
	AudioOutputUnitStop(unit);
	AudioUnitUninitialize(unit);
	AudioComponentInstanceDispose(unit);
	unit = NULL;
}

/// Starts to hear and play, or only to play.
static BOOL start_unit(BOOL hearing) {
	end_unit();
	devices[0] = chosen(NO);
	devices[1] = chosen(YES);
	AudioComponentDescription about = {kAudioUnitType_Output, hearing ? kAudioUnitSubType_VoiceProcessingIO : kAudioUnitSubType_DefaultOutput, kAudioUnitManufacturer_Apple, 0, 0};
	AudioComponent component = AudioComponentFindNext(NULL, &about);
	if (component == NULL || AudioComponentInstanceNew(component, &unit) != noErr) return NO;
	AudioStreamBasicDescription both = format(RATE, NO);
	AURenderCallbackStruct playing = {plays, NULL}, hearingNow = {hears, NULL};
	OSStatus error = AudioUnitSetProperty(unit, kAudioUnitProperty_StreamFormat, kAudioUnitScope_Input, 0, &both, sizeof both);
	error = error ?: AudioUnitSetProperty(unit, kAudioUnitProperty_SetRenderCallback, kAudioUnitScope_Input, 0, &playing, sizeof playing);
	if (hearing) {
		error = error ?: AudioUnitSetProperty(unit, kAudioUnitProperty_StreamFormat, kAudioUnitScope_Output, 1, &both, sizeof both);
		error = error ?: AudioUnitSetProperty(unit, kAudioOutputUnitProperty_SetInputCallback, kAudioUnitScope_Global, 1, &hearingNow, sizeof hearingNow);
		// Somebody's music goes on, hardly quieter.
		AUVoiceIOOtherAudioDuckingConfiguration others = {false, kAUVoiceIOOtherAudioDuckingLevelMin};
		AudioUnitSetProperty(unit, kAUVoiceIOProperty_OtherAudioDuckingConfiguration, kAudioUnitScope_Global, 0, &others, sizeof others);
	}
	error = error ?: AudioUnitInitialize(unit);
	error = error ?: AudioOutputUnitStart(unit);
	if (error != noErr) {
		fprintf(stderr, "the sound did not start: %d\n", (int)error);
		end_unit();
	}
	return error == noErr;
}

/// Opens or closes the microphone, as `wants` says and macOS allows.
static void settle(void) {
	if (!wants) {
		if (listens) {
			listens = NO;
			end_unit();
			heard.taken = heard.put;
			if (said.taken < said.put) start_unit(NO);
		}
		become(CLOSED);
		return;
	}
	switch ([AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeAudio]) {
		case AVAuthorizationStatusAuthorized: break;
		case AVAuthorizationStatusNotDetermined:
			if (state == ASKS) return;
			become(ASKS);
			[AVCaptureDevice requestAccessForMediaType:AVMediaTypeAudio completionHandler:^(BOOL allowed) { dispatch_async(work, ^{ settle(); }); }];
			return;
		default: become(DENIED); return;
	}
	if (listens) return;
	if (chosen(YES) == kAudioObjectUnknown) { become(MISSING); return; }
	listens = start_unit(YES);
	become(listens ? OPENED : MISSING);
}

/// His voice, more of it.
static void say(uint32_t rate, const uint8_t *samples, uint32_t length) {
	if (up == NULL || upRate != rate) {
		if (up != NULL) AudioConverterDispose(up);
		AudioStreamBasicDescription from = format(rate, YES), to = format(RATE, NO);
		up = NULL;
		if (AudioConverterNew(&from, &to, &up) != noErr) return;
		upRate = rate;
	}
	Source source = {samples, length / 2, 2};
	static float out[4096];
	for (;;) {
		UInt32 count = 4096;
		AudioBufferList list = {1, {{1, sizeof out, out}}};
		OSStatus error = AudioConverterFillComplexBuffer(up, feeds, &source, &count, &list, NULL);
		put(&said, out, count);
		if (error != noErr || count == 0) break;
	}
	came += length / 2;
	cameAt = said.put;
	if (unit == NULL) start_unit(NO);
}

/// What was heard goes out; how much of his voice was, too.
static void send_heard(void) {
	uint64_t count = heard.put - heard.taken;
	if (count > 0) {
		static float in[HEARD_ROOM];
		static int16_t out[HEARD_ROOM];
		for (uint64_t i = 0; i < count; i++) in[i] = heard.samples[(heard.taken + i) % heard.room];
		heard.taken += count;
		Source source = {in, (UInt32)count, 4};
		UInt32 made = HEARD_ROOM;
		AudioBufferList list = {1, {{1, sizeof out, out}}};
		AudioConverterFillComplexBuffer(down, feeds, &source, &made, &list, NULL);
		if (made > 0 && listens) tell(HEARD, 0, out, made * 2);
	}
	// All of it was heard: the body counts in samples as it sent them.
	if (told != came && MAX(said.taken, hushed) >= cameAt) {
		told = came;
		tell(PLAYED, (uint32_t)told, NULL, 0);
		if (!listens) end_unit();
	}
}

/// Another speaker or microphone was chosen, or the last one is gone.
static void look(void) {
	if (wants && !listens) settle();
	if (unit != NULL && (devices[0] != chosen(NO) || (listens && devices[1] != chosen(YES)))) {
		BOOL hearing = listens;
		if (!start_unit(hearing) && hearing) { listens = NO; become(MISSING); }
	}
}

static BOOL take(void *to, size_t length) {
	for (size_t at = 0; at < length;) {
		ssize_t got = read(STDIN_FILENO, (char *)to + at, length - at);
		if (got <= 0) return NO;
		at += got;
	}
	return YES;
}

static dispatch_source_t every(uint64_t time, dispatch_block_t does) {
	dispatch_source_t timer = dispatch_source_create(DISPATCH_SOURCE_TYPE_TIMER, 0, 0, work);
	dispatch_source_set_timer(timer, DISPATCH_TIME_NOW, time, time / 10);
	dispatch_source_set_event_handler(timer, does);
	dispatch_resume(timer);
	return timer;
}

int main(void) {
	signal(SIGPIPE, SIG_IGN);
	work = dispatch_queue_create("ears", DISPATCH_QUEUE_SERIAL);
	AudioStreamBasicDescription from = format(RATE, NO), to = format(HEARD_RATE, YES);
	if (AudioConverterNew(&from, &to, &down) != noErr) return 1;
	dispatch_source_t sends = every(SENDS, ^{ send_heard(); }), looks = every(LOOKS, ^{ look(); });
	// The main thread is AppKit's or nobody's: macOS puts its question there itself.
	[NSThread detachNewThreadWithBlock:^{
		uint8_t head[9];
		uint32_t length, id;
		while (take(head, 9)) {
			memcpy(&length, head, 4);
			memcpy(&id, head + 5, 4);
			if (length < 5 || length > 1 << 20) break;
			NSMutableData *body = [NSMutableData dataWithLength:length - 5];
			if (!take(body.mutableBytes, body.length)) break;
			uint8_t kind = head[4];
			dispatch_async(work, ^{
				if (kind == VOICE && id >= 8000 && id <= 96000) say(id, body.bytes, (uint32_t)body.length);
				else if (kind == ORDER && id == HUSH) hushed = said.put;
				else if (kind == ORDER) { wants = id == OPEN; settle(); }
			});
		}
		exit(0);
	}];
	dispatch_main();
	(void)sends; (void)looks;
}
