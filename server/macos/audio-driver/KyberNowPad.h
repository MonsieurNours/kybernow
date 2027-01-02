// KyberNow : la carte son d'une DualSense (docs/dualsense.md, « Son de la
// manette »), incluse par KyberNowAudio.c.
//
// La manette virtuelle du Mac (CoreHID) n'a pas de carte son. Deux appareils de
// plus la remplacent, quatre voies à 48 kHz, qui partagent un anneau :
//
// - « DualSense Wireless Controller », la sortie que voient les jeux : deux
//   voies pour le haut-parleur, deux pour les vibrations fines. Elle se dit
//   branchée en USB, avec les identifiants de Sony dans son modèle, comme la
//   vraie : c'est à cela que les jeux la reconnaissent. Jamais la sortie par
//   défaut du Mac.
// - « KyberNow Manette (retour) », une entrée cachée où la Station lit ce que
//   les jeux y jouent.
//
// La carte n'existe que tant que la Station la lit : la lecture commence, elle
// apparaît ; la session finit, ou la Station s'arrête, elle disparaît.

#define kPadUID "fr.leslignesclaires.kybernow.manette"
#define kPadName "DualSense Wireless Controller"
#define kPadMaker "Sony Interactive Entertainment"
#define kPadModelUID "DualSense Wireless Controller:054C:0CE6"
#define kPadReturnUID "fr.leslignesclaires.kybernow.manette.retour"
#define kPadReturnName "KyberNow Manette (retour)"
#define kPadReturnModelUID "fr.leslignesclaires.kybernow.manette.model"
#define kPadRate 48000.0
#define kPadChannels 4

static Float32 gPadRing[kRingFrames * kPadChannels];
/// Image de fin de ce qui a été joué dans l'anneau. Écrite et lue par les fils
/// temps réel des deux appareils.
static _Atomic Float64 gPadWrittenUntil = 0.0;
static UInt32 gPadIORunning = 0, gPadReturnIORunning = 0;
static bool gPadActive = true, gPadReturnActive = true;
static pthread_mutex_t gPadIOMutex = PTHREAD_MUTEX_INITIALIZER;
static UInt64 gPadAnchorHostTime = 0;
static UInt64 gPadNumberTimeStamps = 0;
static Float64 gPadHostTicksPerFrame = 0.0;

/// Les appareils du module, la carte de la manette seulement quand la Station
/// la lit. Rend leur nombre.
static UInt32 DeviceList(AudioObjectID ids[5]) {
    pthread_mutex_lock(&gStateMutex);
    bool pad = gPadReturnIORunning > 0;
    pthread_mutex_unlock(&gStateMutex);
    UInt32 n = 0;
    ids[n++] = kObjectDevice;
    ids[n++] = kObjectMic;
    ids[n++] = kObjectMicFeed;
    ids[n++] = kObjectPadReturn;
    if (pad) ids[n++] = kObjectPad;
    return n;
}

static bool PadScope(AudioObjectID device, AudioObjectPropertyScope scope) {
    return scope == kAudioObjectPropertyScopeGlobal ||
           scope == (device == kObjectPad ? kAudioObjectPropertyScopeOutput : kAudioObjectPropertyScopeInput);
}

static OSStatus Pad_GetPropertyDataSize(AudioObjectID id, const AudioObjectPropertyAddress *a, UInt32 *out) {
    bool device = IsPadDevice(id);
    switch (a->mSelector) {
    case kAudioObjectPropertyBaseClass:
    case kAudioObjectPropertyClass: *out = sizeof(AudioClassID); return 0;
    case kAudioObjectPropertyOwner: *out = sizeof(AudioObjectID); return 0;
    case kAudioObjectPropertyName: *out = sizeof(CFStringRef); return 0;
    case kAudioObjectPropertyOwnedObjects: *out = device && PadScope(id, a->mScope) ? sizeof(AudioObjectID) : 0; return 0;
    }
    if (device) {
        switch (a->mSelector) {
        case kAudioObjectPropertyManufacturer:
        case kAudioDevicePropertyDeviceUID:
        case kAudioDevicePropertyModelUID: *out = sizeof(CFStringRef); return 0;
        case kAudioDevicePropertyTransportType:
        case kAudioDevicePropertyClockDomain:
        case kAudioDevicePropertyDeviceIsAlive:
        case kAudioDevicePropertyDeviceIsRunning:
        case kAudioDevicePropertyDeviceCanBeDefaultDevice:
        case kAudioDevicePropertyDeviceCanBeDefaultSystemDevice:
        case kAudioDevicePropertyLatency:
        case kAudioDevicePropertySafetyOffset:
        case kAudioDevicePropertyIsHidden:
        case kAudioDevicePropertyZeroTimeStampPeriod:
        case kAudioDevicePropertyClockIsStable: *out = sizeof(UInt32); return 0;
        case kAudioDevicePropertyRelatedDevices: *out = sizeof(AudioObjectID); return 0;
        case kAudioDevicePropertyStreams: *out = PadScope(id, a->mScope) ? sizeof(AudioObjectID) : 0; return 0;
        case kAudioObjectPropertyControlList: *out = 0; return 0;
        case kAudioDevicePropertyNominalSampleRate: *out = sizeof(Float64); return 0;
        case kAudioDevicePropertyAvailableNominalSampleRates: *out = sizeof(AudioValueRange); return 0;
        case kAudioDevicePropertyPreferredChannelsForStereo: *out = 2 * sizeof(UInt32); return 0;
        case kAudioDevicePropertyPreferredChannelLayout: *out = offsetof(AudioChannelLayout, mChannelDescriptions); return 0;
        }
        return kAudioHardwareUnknownPropertyError;
    }
    switch (a->mSelector) {
    case kAudioStreamPropertyIsActive:
    case kAudioStreamPropertyDirection:
    case kAudioStreamPropertyTerminalType:
    case kAudioStreamPropertyStartingChannel:
    case kAudioStreamPropertyLatency: *out = sizeof(UInt32); return 0;
    case kAudioStreamPropertyVirtualFormat:
    case kAudioStreamPropertyPhysicalFormat: *out = sizeof(AudioStreamBasicDescription); return 0;
    case kAudioStreamPropertyAvailableVirtualFormats:
    case kAudioStreamPropertyAvailablePhysicalFormats: *out = sizeof(AudioStreamRangedDescription); return 0;
    }
    return kAudioHardwareUnknownPropertyError;
}

static OSStatus Pad_GetPropertyData(AudioObjectID id, const AudioObjectPropertyAddress *a, UInt32 inDataSize, UInt32 *outSize, void *outData) {
    bool game = id == kObjectPad || id == kObjectPadStream;
    pthread_mutex_lock(&gStateMutex);
    bool running = (game ? gPadIORunning : gPadReturnIORunning) > 0;
    bool active = game ? gPadActive : gPadReturnActive;
    bool alive = !game || gPadReturnIORunning > 0;
    pthread_mutex_unlock(&gStateMutex);
    CFStringRef name = game ? CFSTR(kPadName) : CFSTR(kPadReturnName);
    if (IsPadDevice(id)) {
        switch (a->mSelector) {
        case kAudioObjectPropertyBaseClass: PUT(AudioClassID, kAudioObjectClassID);
        case kAudioObjectPropertyClass: PUT(AudioClassID, kAudioDeviceClassID);
        case kAudioObjectPropertyOwner: PUT(AudioObjectID, kObjectPlugIn);
        case kAudioObjectPropertyName: PUT(CFStringRef, name);
        case kAudioObjectPropertyManufacturer: PUT(CFStringRef, game ? CFSTR(kPadMaker) : CFSTR(kManufacturer));
        case kAudioDevicePropertyDeviceUID: PUT(CFStringRef, game ? CFSTR(kPadUID) : CFSTR(kPadReturnUID));
        case kAudioDevicePropertyModelUID: PUT(CFStringRef, game ? CFSTR(kPadModelUID) : CFSTR(kPadReturnModelUID));
        case kAudioDevicePropertyTransportType:
            PUT(UInt32, game ? kAudioDeviceTransportTypeUSB : kAudioDeviceTransportTypeVirtual);
        case kAudioDevicePropertyRelatedDevices: PUT(AudioObjectID, id);
        case kAudioDevicePropertyClockDomain: PUT(UInt32, 0x6B6E6D70); // 'knmp' : une horloge commune aux deux
        case kAudioDevicePropertyDeviceIsAlive: PUT(UInt32, alive);
        case kAudioDevicePropertyDeviceIsRunning: PUT(UInt32, running);
        // Jamais par défaut : tout le son du Mac partirait dans la manette.
        case kAudioDevicePropertyDeviceCanBeDefaultDevice:
        case kAudioDevicePropertyDeviceCanBeDefaultSystemDevice: PUT(UInt32, 0);
        case kAudioDevicePropertyLatency: PUT(UInt32, kLatency);
        case kAudioDevicePropertySafetyOffset: PUT(UInt32, kSafetyOffset);
        case kAudioDevicePropertyIsHidden: PUT(UInt32, game ? 0 : 1);
        case kAudioDevicePropertyZeroTimeStampPeriod: PUT(UInt32, kRingFrames);
        case kAudioDevicePropertyClockIsStable: PUT(UInt32, 1);
        case kAudioObjectPropertyOwnedObjects:
        case kAudioDevicePropertyStreams:
            *outSize = 0;
            if (PadScope(id, a->mScope) && inDataSize >= sizeof(AudioObjectID)) PUT(AudioObjectID, game ? kObjectPadStream : kObjectPadReturnStream);
            return 0;
        case kAudioObjectPropertyControlList: *outSize = 0; return 0;
        case kAudioDevicePropertyNominalSampleRate: PUT(Float64, kPadRate);
        case kAudioDevicePropertyAvailableNominalSampleRates: PUT(AudioValueRange, ((AudioValueRange){kPadRate, kPadRate}));
        case kAudioDevicePropertyPreferredChannelsForStereo:
            NEED(2 * sizeof(UInt32));
            ((UInt32 *)outData)[0] = 1;
            ((UInt32 *)outData)[1] = 2;
            *outSize = 2 * sizeof(UInt32);
            return 0;
        case kAudioDevicePropertyPreferredChannelLayout: {
            UInt32 sz = offsetof(AudioChannelLayout, mChannelDescriptions);
            NEED(sz);
            AudioChannelLayout *l = outData;
            memset(l, 0, sz);
            l->mChannelLayoutTag = kAudioChannelLayoutTag_Quadraphonic; // L R Ls Rs, comme la vraie
            *outSize = sz;
            return 0;
        }
        }
        return kAudioHardwareUnknownPropertyError;
    }
    switch (a->mSelector) {
    case kAudioObjectPropertyBaseClass: PUT(AudioClassID, kAudioObjectClassID);
    case kAudioObjectPropertyClass: PUT(AudioClassID, kAudioStreamClassID);
    case kAudioObjectPropertyOwner: PUT(AudioObjectID, game ? kObjectPad : kObjectPadReturn);
    case kAudioObjectPropertyOwnedObjects: *outSize = 0; return 0;
    case kAudioObjectPropertyName: PUT(CFStringRef, name);
    case kAudioStreamPropertyIsActive: PUT(UInt32, active);
    case kAudioStreamPropertyDirection: PUT(UInt32, game ? 0 : 1);
    case kAudioStreamPropertyTerminalType: PUT(UInt32, game ? kAudioStreamTerminalTypeSpeaker : kAudioStreamTerminalTypeLine);
    case kAudioStreamPropertyStartingChannel: PUT(UInt32, 1);
    case kAudioStreamPropertyLatency: PUT(UInt32, kLatency);
    case kAudioStreamPropertyVirtualFormat:
    case kAudioStreamPropertyPhysicalFormat: PUT(AudioStreamBasicDescription, FormatFor(kPadRate, kPadChannels));
    case kAudioStreamPropertyAvailableVirtualFormats:
    case kAudioStreamPropertyAvailablePhysicalFormats:
        PUT(AudioStreamRangedDescription, ((AudioStreamRangedDescription){FormatFor(kPadRate, kPadChannels), {kPadRate, kPadRate}}));
    }
    return kAudioHardwareUnknownPropertyError;
}

static OSStatus Pad_SetPropertyData(AudioObjectID id, const AudioObjectPropertyAddress *a, UInt32 inDataSize, const void *inData) {
    bool stream = !IsPadDevice(id);
    if (stream && a->mSelector == kAudioStreamPropertyIsActive) {
        if (inDataSize != sizeof(UInt32)) return kAudioHardwareBadPropertySizeError;
        pthread_mutex_lock(&gStateMutex);
        *(id == kObjectPadStream ? &gPadActive : &gPadReturnActive) = *(const UInt32 *)inData != 0;
        pthread_mutex_unlock(&gStateMutex);
        AudioObjectPropertyAddress changed = {kAudioStreamPropertyIsActive, kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyElementMain};
        if (gHost) gHost->PropertiesChanged(gHost, id, 1, &changed);
        return 0;
    }
    // Un seul format : le même, redemandé, est accepté.
    if (stream && (a->mSelector == kAudioStreamPropertyVirtualFormat || a->mSelector == kAudioStreamPropertyPhysicalFormat)) {
        if (inDataSize != sizeof(AudioStreamBasicDescription)) return kAudioHardwareBadPropertySizeError;
        const AudioStreamBasicDescription *f = inData;
        return f->mSampleRate == kPadRate && f->mChannelsPerFrame == kPadChannels ? 0 : kAudioDeviceUnsupportedFormatError;
    }
    if (!stream && a->mSelector == kAudioDevicePropertyNominalSampleRate) {
        if (inDataSize != sizeof(Float64)) return kAudioHardwareBadPropertySizeError;
        return *(const Float64 *)inData == kPadRate ? 0 : kAudioHardwareIllegalOperationError;
    }
    return kAudioHardwareUnknownPropertyError;
}

/// La carte apparaît ou disparaît : dit à part, l'hôte tient ses verrous
/// pendant le départ et l'arrêt d'une lecture.
static void PadListChanged(void) {
    if (gHost == NULL) return;
    dispatch_async(dispatch_get_global_queue(DISPATCH_QUEUE_PRIORITY_DEFAULT, 0), ^{
        AudioObjectPropertyAddress changed[2] = {
            {kAudioPlugInPropertyDeviceList, kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyElementMain},
            {kAudioObjectPropertyOwnedObjects, kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyElementMain},
        };
        gHost->PropertiesChanged(gHost, kObjectPlugIn, 2, changed);
    });
}

static OSStatus Pad_StartIO(AudioObjectID id) {
    pthread_mutex_lock(&gStateMutex);
    if (gPadIORunning == 0 && gPadReturnIORunning == 0) {
        atomic_store(&gPadWrittenUntil, 0.0);
        memset(gPadRing, 0, sizeof(gPadRing));
        pthread_mutex_lock(&gPadIOMutex);
        struct mach_timebase_info tb;
        mach_timebase_info(&tb);
        gPadHostTicksPerFrame = (1e9 * (Float64)tb.denom / (Float64)tb.numer) / kPadRate;
        gPadNumberTimeStamps = 0;
        gPadAnchorHostTime = mach_absolute_time();
        pthread_mutex_unlock(&gPadIOMutex);
    }
    bool appears = id == kObjectPadReturn && gPadReturnIORunning == 0;
    (*(id == kObjectPad ? &gPadIORunning : &gPadReturnIORunning))++;
    pthread_mutex_unlock(&gStateMutex);
    if (appears) PadListChanged();
    return 0;
}

static OSStatus Pad_StopIO(AudioObjectID id) {
    pthread_mutex_lock(&gStateMutex);
    UInt32 *running = id == kObjectPad ? &gPadIORunning : &gPadReturnIORunning;
    bool was = *running > 0;
    if (was) (*running)--;
    bool leaves = was && id == kObjectPadReturn && gPadReturnIORunning == 0;
    pthread_mutex_unlock(&gStateMutex);
    if (leaves) PadListChanged();
    return 0;
}

static OSStatus Pad_GetZeroTimeStamp(Float64 *outSampleTime, UInt64 *outHostTime, UInt64 *outSeed) {
    pthread_mutex_lock(&gPadIOMutex);
    UInt64 now = mach_absolute_time();
    Float64 ticksPerRing = gPadHostTicksPerFrame * (Float64)kRingFrames;
    UInt64 next = gPadAnchorHostTime + (UInt64)((Float64)(gPadNumberTimeStamps + 1) * ticksPerRing);
    if (next <= now) gPadNumberTimeStamps++;
    *outSampleTime = (Float64)(gPadNumberTimeStamps * kRingFrames);
    *outHostTime = gPadAnchorHostTime + (UInt64)((Float64)gPadNumberTimeStamps * ticksPerRing);
    *outSeed = 1;
    pthread_mutex_unlock(&gPadIOMutex);
    return 0;
}

/// Le jeu écrit l'anneau ; la Station y lit ce qui a été joué depuis moins d'un
/// tour, sinon du silence.
static OSStatus Pad_DoIO(AudioObjectID stream, UInt32 op, UInt32 frames, const AudioServerPlugInIOCycleInfo *info, void *main) {
    Float32 *buf = main;
    const size_t frame = kPadChannels * sizeof(Float32);
    if (op == kAudioServerPlugInIOOperationWriteMix && stream == kObjectPadStream) {
        Float64 t = info->mOutputTime.mSampleTime;
        UInt64 start = (UInt64)t % kRingFrames;
        UInt32 first = (UInt32)((start + frames <= kRingFrames) ? frames : kRingFrames - start);
        memcpy(&gPadRing[start * kPadChannels], buf, first * frame);
        if (first < frames) memcpy(gPadRing, buf + (size_t)first * kPadChannels, (frames - first) * frame);
        if (t + frames > atomic_load(&gPadWrittenUntil)) atomic_store(&gPadWrittenUntil, t + frames);
    } else if (op == kAudioServerPlugInIOOperationReadInput && stream == kObjectPadReturnStream) {
        Float64 t = info->mInputTime.mSampleTime;
        Float64 until = atomic_load(&gPadWrittenUntil);
        for (UInt32 i = 0; i < frames; i++) {
            Float64 s = t + i;
            bool fresh = s >= 0 && s < until && s + kRingFrames > until;
            if (fresh) memcpy(&buf[i * kPadChannels], &gPadRing[((UInt64)s % kRingFrames) * kPadChannels], frame);
            else memset(&buf[i * kPadChannels], 0, frame);
        }
    }
    return 0;
}
