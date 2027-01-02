// Essai de la carte son de la manette (KyberNowPad.h) : le module est appelé
// comme le ferait coreaudiod, dans ce programme. Rien n'est installé, aucun son
// n'est joué. tests/run.sh
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

#include "../KyberNowAudio.c"

static int gFailures = 0;
#define CHECK(c) do { if (!(c)) { printf("ÉCHEC ligne %d : %s\n", __LINE__, #c); gFailures++; } } while (0)

static _Atomic int gListChanges = 0;
static OSStatus Changed(AudioServerPlugInHostRef h, AudioObjectID id, UInt32 n, const AudioObjectPropertyAddress *a) {
    (void)h;
    if (id == kObjectPlugIn && n > 0 && a[0].mSelector == kAudioPlugInPropertyDeviceList) atomic_fetch_add(&gListChanges, 1);
    return 0;
}
static AudioServerPlugInHostInterface gFakeHost = {.PropertiesChanged = Changed};

static AudioObjectPropertyAddress At(AudioObjectPropertySelector s, AudioObjectPropertyScope scope) {
    return (AudioObjectPropertyAddress){s, scope, kAudioObjectPropertyElementMain};
}

static UInt32 Get(AudioObjectID id, AudioObjectPropertySelector s, AudioObjectPropertyScope scope, void *out, UInt32 room) {
    AudioObjectPropertyAddress a = At(s, scope);
    UInt32 size = 0;
    return (*gDriverRef)->GetPropertyData(gDriverRef, id, 0, &a, 0, NULL, room, &size, out) == 0 ? size : UINT32_MAX;
}

static UInt32 Number(AudioObjectID id, AudioObjectPropertySelector s, AudioObjectPropertyScope scope) {
    UInt32 v = 0;
    CHECK(Get(id, s, scope, &v, sizeof(v)) == sizeof(v));
    return v;
}

/// La carte est-elle dans la liste que lisent les jeux ?
static bool Listed(void) {
    AudioObjectID ids[16];
    UInt32 n = Get(kObjectPlugIn, kAudioPlugInPropertyDeviceList, kAudioObjectPropertyScopeGlobal, ids, sizeof(ids));
    AudioObjectPropertyAddress a = At(kAudioPlugInPropertyDeviceList, kAudioObjectPropertyScopeGlobal);
    UInt32 announced = 0;
    CHECK((*gDriverRef)->GetPropertyDataSize(gDriverRef, kObjectPlugIn, 0, &a, 0, NULL, &announced) == 0 && announced == n);
    bool found = false;
    for (UInt32 i = 0; i < n / sizeof(AudioObjectID); i++) found |= ids[i] == kObjectPad;
    return found;
}

static AudioObjectID Find(const char *uid) {
    CFStringRef s = CFStringCreateWithCString(NULL, uid, kCFStringEncodingUTF8);
    AudioObjectPropertyAddress a = At(kAudioPlugInPropertyTranslateUIDToDevice, kAudioObjectPropertyScopeGlobal);
    AudioObjectID id = 0;
    UInt32 size = 0;
    (*gDriverRef)->GetPropertyData(gDriverRef, kObjectPlugIn, 0, &a, sizeof(s), &s, sizeof(id), &size, &id);
    CFRelease(s);
    return id;
}

static void IO(AudioObjectID device, AudioObjectID stream, UInt32 op, Float64 at, Float32 *buf, UInt32 frames) {
    AudioServerPlugInIOCycleInfo info;
    memset(&info, 0, sizeof(info));
    info.mInputTime.mSampleTime = at;
    info.mOutputTime.mSampleTime = at;
    CHECK((*gDriverRef)->DoIOOperation(gDriverRef, device, stream, 1, op, frames, &info, buf, NULL) == 0);
}

int main(void) {
    const AudioServerPlugInDriverInterface *d = *gDriverRef;
    CHECK(KyberNowAudio_Create(NULL, kAudioServerPlugInTypeUUID) == (void *)gDriverRef);
    CHECK(d->Initialize(gDriverRef, &gFakeHost) == 0);

    // Hors session : rien à voir pour les jeux, l'entrée de retour cachée.
    CHECK(!Listed() && Find(kPadUID) == kAudioObjectUnknown);
    AudioObjectID back = Find(kPadReturnUID);
    CHECK(back == kObjectPadReturn && Number(back, kAudioDevicePropertyIsHidden, kAudioObjectPropertyScopeGlobal) == 1);

    // La Station lit : la carte apparaît, comme une vraie, jamais par défaut.
    CHECK(d->StartIO(gDriverRef, back, 1) == 0);
    CHECK(Listed() && Find(kPadUID) == kObjectPad);
    CFStringRef name = NULL, model = NULL;
    Get(kObjectPad, kAudioObjectPropertyName, kAudioObjectPropertyScopeGlobal, &name, sizeof(name));
    Get(kObjectPad, kAudioDevicePropertyModelUID, kAudioObjectPropertyScopeGlobal, &model, sizeof(model));
    CHECK(name && CFEqual(name, CFSTR("DualSense Wireless Controller")) && model && CFStringHasSuffix(model, CFSTR(":054C:0CE6")));
    CHECK(Number(kObjectPad, kAudioDevicePropertyTransportType, kAudioObjectPropertyScopeGlobal) == kAudioDeviceTransportTypeUSB);
    CHECK(Number(kObjectPad, kAudioDevicePropertyDeviceCanBeDefaultDevice, kAudioObjectPropertyScopeOutput) == 0);
    CHECK(Number(kObjectPad, kAudioDevicePropertyDeviceCanBeDefaultSystemDevice, kAudioObjectPropertyScopeOutput) == 0);
    AudioObjectID stream = 0;
    CHECK(Get(kObjectPad, kAudioDevicePropertyStreams, kAudioObjectPropertyScopeOutput, &stream, sizeof(stream)) == sizeof(stream) && stream == kObjectPadStream);
    CHECK(Get(kObjectPad, kAudioDevicePropertyStreams, kAudioObjectPropertyScopeInput, &stream, sizeof(stream)) == 0);
    AudioStreamBasicDescription f;
    CHECK(Get(kObjectPadStream, kAudioStreamPropertyVirtualFormat, kAudioObjectPropertyScopeGlobal, &f, sizeof(f)) == sizeof(f));
    CHECK(f.mChannelsPerFrame == 4 && f.mSampleRate == 48000.0);
    // Toute propriété annoncée se lit à la taille dite.
    AudioObjectPropertySelector all[] = {'bcls', 'clas', 'stdv', 'lnam', 'lmak', 'ownd', 'uid ', 'muid', 'tran', 'akin', 'clkd', 'livn', 'goin', 'dflt', 'sflt',
                                         'ltnc', 'stm#', 'ctrl', 'saft', 'nsrt', 'nsr#', 'hidn', 'dch2', 'srnd', 'ring', 'cstb', 'sact', 'sdir', 'term', 'schn', 'sfmt', 'pft ', 'sfma', 'pfta'};
    for (AudioObjectID id = kObjectPad; id <= kObjectPadReturnStream; id++)
        for (size_t i = 0; i < sizeof(all) / sizeof(all[0]); i++) {
            AudioObjectPropertyAddress a = At(all[i], kAudioObjectPropertyScopeGlobal);
            UInt32 size = 0;
            char room[512];
            if (d->GetPropertyDataSize(gDriverRef, id, 0, &a, 0, NULL, &size) != 0) continue;
            CHECK(Get(id, all[i], kAudioObjectPropertyScopeGlobal, room, sizeof(room)) == size);
            if (size > 0) CHECK(Get(id, all[i], kAudioObjectPropertyScopeGlobal, room, size - 1) != size);
        }

    // Un jeu joue ; la Station l'entend, voie par voie, aussi à la fin de
    // l'anneau, et n'entend que du silence hors de ce qui a été joué.
    Boolean will = false, place = false;
    d->WillDoIOOperation(gDriverRef, kObjectPad, 2, kAudioServerPlugInIOOperationWriteMix, &will, &place);
    CHECK(will);
    d->WillDoIOOperation(gDriverRef, kObjectPad, 2, kAudioServerPlugInIOOperationReadInput, &will, &place);
    CHECK(!will);
    CHECK(d->StartIO(gDriverRef, kObjectPad, 2) == 0);
    Float32 played[480 * 4], heard[480 * 4];
    Float64 at = kRingFrames - 100;
    for (UInt32 i = 0; i < 480 * 4; i++) played[i] = (Float32)(i % 4 + 1) * 0.1f + (Float32)(i / 4) * 1e-5f;
    IO(kObjectPad, kObjectPadStream, kAudioServerPlugInIOOperationWriteMix, at, played, 480);
    IO(back, kObjectPadReturnStream, kAudioServerPlugInIOOperationReadInput, at, heard, 480);
    CHECK(memcmp(played, heard, sizeof(played)) == 0);
    IO(back, kObjectPadReturnStream, kAudioServerPlugInIOOperationReadInput, at + 480, heard, 480);
    for (UInt32 i = 0; i < 480 * 4; i++) CHECK(heard[i] == 0.0f);
    IO(back, kObjectPadReturnStream, kAudioServerPlugInIOOperationReadInput, at + kRingFrames, heard, 480);
    for (UInt32 i = 0; i < 480 * 4; i++) CHECK(heard[i] == 0.0f);
    // La sortie « KyberNow » n'a rien entendu.
    for (UInt32 i = 0; i < kRingFrames * kMaxChannels; i++) CHECK(gRing[i] == 0.0f);

    // L'horloge avance, et ne recule pas.
    Float64 t1, t2;
    UInt64 h1, h2, seed;
    d->GetZeroTimeStamp(gDriverRef, kObjectPad, 2, &t1, &h1, &seed);
    usleep(360000);
    d->GetZeroTimeStamp(gDriverRef, back, 1, &t2, &h2, &seed);
    CHECK(t2 == t1 + kRingFrames && h2 > h1);

    // La Station s'arrête, même pendant que le jeu joue : plus de carte.
    CHECK(d->StopIO(gDriverRef, back, 1) == 0);
    CHECK(!Listed() && Number(kObjectPad, kAudioDevicePropertyDeviceIsAlive, kAudioObjectPropertyScopeGlobal) == 0);
    CHECK(d->StopIO(gDriverRef, kObjectPad, 2) == 0);
    CHECK(d->StopIO(gDriverRef, back, 1) == 0); // un arrêt de trop ne compte pas
    for (int i = 0; i < 200 && atomic_load(&gListChanges) < 2; i++) usleep(1000);
    CHECK(atomic_load(&gListChanges) == 2);

    printf(gFailures ? "%d échec(s)\n" : "carte son de la manette : tout passe\n", gFailures);
    return gFailures != 0;
}
