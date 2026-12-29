package com.cbishopvelti.beep;

import android.app.Activity;
import android.content.Context;
import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioManager;
import android.media.AudioTrack;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.speech.tts.TextToSpeech;
import android.util.Log;
import android.view.WindowManager;
import java.util.Locale;

/**
 * The phone's test, for src/platform/android.rs: the cues it plays
 * ({@link #play}), what it says at each new level ({@link #say}) and the
 * screen kept on while it runs ({@link #screen}), with {@link TestService}
 * keeping it going should the screen go off anyway.
 *
 * Each cue's tone is made once, the first time it's played, into a static
 * AudioTrack on the media volume (no permission needed), and kept until the
 * test is over. Playing one rewinds only its own track, so a cue cuts its
 * own last one short and never another's: the police roles' bell, which
 * comes with a level's beeps, rings over them, and its samples start with
 * silence so it's heard after them. In a shuttle's beep's place it's a
 * track of its own, the same bell without the silence, on the beat.
 * The Rust side decides when: a cue that's late is never played.
 *
 * The voice is Android's text to speech, made as a test starts
 * ({@link #voice}) so it's ready by the start, when level 1 is said, and
 * let go with the tones. A line is said on the media volume once the cues just played
 * are over (the level's two beeps, and the bell when it comes with them),
 * a new one cutting one still being said short. An engine still starting
 * then says it as soon as it's ready, up to {@link #WAIT_MS} late. Without
 * a voice (none installed, none for any language) nothing is said, and
 * that's logged once. The test ending ({@link #screen} off)
 * drops a line still waiting and stops one being said. The screen going
 * off or the app leaving it doesn't: the test beeps and speaks on.
 *
 * The engine's calls go to its own process and can take a while, so
 * they're made without the lock {@link #play} takes: a cue is never kept
 * waiting on the voice.
 */
public final class Beeper {
    private Beeper() {}

    private static final String TAG = "beep";
    private static final int RATE = 44100;
    /** Each tone fades in and out over this long, so it doesn't click. */
    private static final double FADE_S = 0.005;
    private static final double LOUD = 0.8;
    /** A level's two beeps: each this long, this far apart. */
    private static final double LEVEL_BEEP_S = 0.18;
    private static final double LEVEL_GAP_S = 0.1;
    /**
     * The silence before the bell: the longer of the beeps it comes with
     * (a shuttle's, 0.25 s, or a level's two, 0.46 s), and a little air.
     */
    private static final double BELL_AFTER_S = 2 * LEVEL_BEEP_S + LEVEL_GAP_S + 0.04;
    /** The bell's two notes (E6, then G#6 a major third up), the second this much later. */
    private static final double BELL_LOW_HZ = 1318.5;
    private static final double BELL_HIGH_HZ = 1661.2;
    private static final double BELL_STEP_S = 0.15;
    /** How long each note rings, and how fast it dies away: to a twentieth in 0.4 s. */
    private static final double BELL_NOTE_S = 0.6;
    private static final double BELL_DECAY_S = 0.4 / 3;
    /** The bell's partial, above each note, and how loud it is beside it: why it rings. */
    private static final double BELL_PARTIAL = 2.76;
    private static final double BELL_PARTIAL_LOUD = 0.2;

    /** How long after the test the tones are let go: the end's has played. */
    private static final long RELEASE_MS = 3000;
    /** The pause between the cues just played and what's said after them. */
    private static final long SAY_AFTER_MS = 150;
    /** How late a line may be said, the engine having still been starting. */
    private static final long WAIT_MS = 4000;
    private static final Handler MAIN = new Handler(Looper.getMainLooper());
    /** What the line waiting to be said is posted under, on {@link #MAIN}. */
    private static final Object LINE = new Object();

    /**
     * By cue: 0 a countdown tick, 1 a shuttle, 2 a level, 3 the end, 4 a
     * role's bell after a level's beeps, 5 a beep reached late, 6 a role's
     * bell in a shuttle's beep's place.
     */
    private static final AudioTrack[] TRACKS = new AudioTrack[7];
    /** How long each cue's sound is, ms (once it's made). */
    private static final long[] LENGTHS = new long[TRACKS.length];
    /** What {@link #screen} was last told. */
    private static boolean kept;
    /** When the cues played so far are over, {@link SystemClock#uptimeMillis}. */
    private static long quietAt;
    /** The text to speech engine, from {@link #voice} until {@link #release}. */
    private static TextToSpeech voice;
    /** It started, with a voice to speak in. */
    private static boolean voiceReady;
    /** The line due while the engine was starting, for {@link #ready} to say. */
    private static String unsaid;
    /** Until when it's worth saying, {@link SystemClock#uptimeMillis}. */
    private static long unsaidUntil;
    /** Why there's no voice has been logged, for this engine. */
    private static boolean told;

    /** Plays cue {@code cue} (as {@code crate::run::Cue}, in that order). */
    public static synchronized void play(int cue) {
        if (cue < 0 || cue >= TRACKS.length) {
            return;
        }
        try {
            AudioTrack track = TRACKS[cue];
            if (track == null) {
                short[] samples = tone(cue);
                track = make(samples);
                if (track == null) {
                    return;
                }
                TRACKS[cue] = track;
                LENGTHS[cue] = samples.length * 1000L / RATE;
            } else {
                track.stop();
                track.reloadStaticData();
            }
            track.play();
            quietAt = Math.max(quietAt, SystemClock.uptimeMillis() + LENGTHS[cue]);
        } catch (RuntimeException e) {
            Log.w(TAG, "beep " + cue + ": " + e);
            AudioTrack track = TRACKS[cue];
            TRACKS[cue] = null;
            if (track != null) {
                track.release();
            }
        }
    }

    /**
     * Makes the text to speech engine, if there isn't one, on the main
     * thread: a test is starting, and a new level will be said. It takes a
     * moment to start ({@link #ready}).
     */
    public static void voice(final Context context) {
        final Context app = context.getApplicationContext();
        MAIN.post(() -> {
            synchronized (Beeper.class) {
                if (voice != null) {
                    return;
                }
                told = false;
                voiceReady = false;
            }
            // Only the main thread makes or lets go of it, and its ready
            // comes on the main thread too, after this.
            TextToSpeech made;
            try {
                made = new TextToSpeech(app, Beeper::ready);
            } catch (RuntimeException e) {
                once("voice: " + e);
                return;
            }
            synchronized (Beeper.class) {
                voice = made;
            }
        });
    }

    /**
     * The engine started (or didn't): it speaks English, the UK's if it has
     * it, else in its own default voice, on the media volume as the tones
     * do. No engine, or no voice at all, leaves it not ready.
     */
    private static void ready(int status) {
        TextToSpeech engine;
        synchronized (Beeper.class) {
            engine = voice;
        }
        if (status != TextToSpeech.SUCCESS || engine == null) {
            once("voice: the text to speech engine didn't start (" + status + ")");
            return;
        }
        try {
            engine.setAudioAttributes(attributes(AudioAttributes.CONTENT_TYPE_SPEECH));
            boolean uk = engine.isLanguageAvailable(Locale.UK) >= TextToSpeech.LANG_AVAILABLE
                    && engine.setLanguage(Locale.UK) >= TextToSpeech.LANG_AVAILABLE;
            if (!uk && engine.getDefaultVoice() == null && engine.getVoice() == null) {
                once("voice: the text to speech engine has no voice");
                return;
            }
        } catch (RuntimeException e) {
            once("voice: " + e);
            return;
        }
        String late;
        synchronized (Beeper.class) {
            // Not if it was let go meanwhile.
            voiceReady = voice == engine;
            late = SystemClock.uptimeMillis() <= unsaidUntil ? unsaid : null;
            unsaid = null;
        }
        if (late != null) {
            speak(late);
        }
    }

    /**
     * Says {@code text} once the cues just played are over (the Rust side
     * plays them first), cutting short whatever is still being said. Never
     * waits on the engine: one still starting says it when it's ready, if
     * that's soon ({@link #WAIT_MS}), and one is started should there be
     * none. A line still waiting is dropped for it.
     */
    public static synchronized void say(Context context, final String text) {
        if (voice == null) {
            once("voice: not started");
            voice(context);
        }
        long wait = Math.max(0, quietAt - SystemClock.uptimeMillis()) + SAY_AFTER_MS;
        MAIN.removeCallbacksAndMessages(LINE);
        MAIN.postAtTime(() -> speak(text), LINE, SystemClock.uptimeMillis() + wait);
    }

    /**
     * Says {@code text} now, on the main thread, if the test is still on: or
     * leaves it for {@link #ready} when the voice isn't yet.
     */
    private static void speak(String text) {
        TextToSpeech engine;
        synchronized (Beeper.class) {
            if (!kept) {
                return;
            }
            if (voice == null || !voiceReady) {
                once("voice: not ready yet");
                unsaid = text;
                unsaidUntil = SystemClock.uptimeMillis() + WAIT_MS;
                return;
            }
            engine = voice;
            unsaid = null;
        }
        try {
            if (engine.speak(text, TextToSpeech.QUEUE_FLUSH, null, "level") != TextToSpeech.SUCCESS) {
                once("voice: couldn't say it");
            }
        } catch (RuntimeException e) {
            once("voice: " + e);
        }
    }

    /**
     * On the main thread, where lines are said: drops the line waiting and
     * stops the one being said.
     */
    private static void silence() {
        MAIN.removeCallbacksAndMessages(LINE);
        TextToSpeech engine;
        synchronized (Beeper.class) {
            engine = voice;
            unsaid = null;
        }
        if (engine != null) {
            try {
                engine.stop();
            } catch (RuntimeException e) {
                Log.w(TAG, "voice: " + e);
            }
        }
    }

    /** Logs why the voice says nothing, the first time only for this engine. */
    private static synchronized void once(String why) {
        if (!told) {
            told = true;
            Log.w(TAG, why);
        }
    }

    /**
     * Keeps the screen on (a test is counting down or running), or lets it
     * go off again, hushing the voice ({@link #silence}), and, a little later
     * (the end's tone has played), lets the tones and the voice go. While on,
     * the volume keys set the media volume, which the cues play on, and
     * {@link TestService} runs, so the test beeps on should the screen be
     * turned off (the power button) or the app left.
     */
    public static void screen(final Activity activity, final boolean on) {
        synchronized (Beeper.class) {
            kept = on;
        }
        activity.runOnUiThread(() -> {
            if (on) {
                activity.getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                activity.setVolumeControlStream(AudioManager.STREAM_MUSIC);
                TestService.start(activity);
            } else {
                TestService.stop(activity);
                activity.getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                activity.setVolumeControlStream(AudioManager.USE_DEFAULT_STREAM_TYPE);
                silence();
                activity.getWindow().getDecorView().postDelayed(Beeper::release, RELEASE_MS);
            }
        });
    }

    /** Lets the tones and the voice go, unless a test has started again since. */
    private static void release() {
        TextToSpeech engine;
        synchronized (Beeper.class) {
            if (kept) {
                return;
            }
            for (int i = 0; i < TRACKS.length; i++) {
                if (TRACKS[i] != null) {
                    TRACKS[i].release();
                    TRACKS[i] = null;
                }
            }
            engine = voice;
            voice = null;
            voiceReady = false;
        }
        MAIN.removeCallbacksAndMessages(LINE);
        if (engine != null) {
            try {
                engine.shutdown();
            } catch (RuntimeException e) {
                Log.w(TAG, "voice: " + e);
            }
        }
    }

    /** The cue's sound, 16-bit mono samples. */
    private static short[] tone(int cue) {
        switch (cue) {
            case 0: // A tick of the countdown: short and high.
                return beeps(1320, 0.08, 1, 0);
            case 1: // A shuttle: one beep.
                return beeps(1000, 0.25, 1, 0);
            case 2: // A level (and the start): two.
                return beeps(1000, LEVEL_BEEP_S, 2, LEVEL_GAP_S);
            case 4: // A role's standard reached: a bell, after the beeps.
                return bell(BELL_AFTER_S);
            case 5: // A beep reached late: two short and low, unlike any beep.
                return beeps(520, 0.1, 2, 0.08);
            case 6: // A role's standard reached, in a shuttle's beep's place.
                return bell(0);
            default: // The end: one long, lower.
                return beeps(740, 0.9, 1, 0);
        }
    }

    /**
     * The police roles' bell: after {@code after} s of silence, two
     * rising notes, each struck (a fast rise) and dying away, with a quiet
     * partial {@link #BELL_PARTIAL} times its pitch that dies faster, so it
     * rings like a bell rather than beeps.
     */
    private static short[] bell(double after) {
        int lead = (int) (after * RATE);
        int step = (int) (BELL_STEP_S * RATE);
        int one = (int) (BELL_NOTE_S * RATE);
        double[] mix = new double[lead + step + one];
        double[] notes = {BELL_LOW_HZ, BELL_HIGH_HZ};
        int fade = (int) (FADE_S * RATE);
        for (int n = 0; n < notes.length; n++) {
            double hz = notes[n];
            for (int i = 0; i < one; i++) {
                double t = i / (double) RATE;
                double env = Math.min(1.0, Math.min(i, one - 1 - i) / (double) fade);
                double note = Math.sin(2 * Math.PI * hz * t) * Math.exp(-t / BELL_DECAY_S);
                double partial = Math.sin(2 * Math.PI * hz * BELL_PARTIAL * t)
                        * Math.exp(-2 * t / BELL_DECAY_S) * BELL_PARTIAL_LOUD;
                mix[lead + n * step + i] += (note + partial) * env;
            }
        }
        // At its loudest (the two notes ringing together) as loud as a beep.
        double peak = 1e-9;
        for (double v : mix) {
            peak = Math.max(peak, Math.abs(v));
        }
        short[] out = new short[mix.length];
        for (int i = 0; i < mix.length; i++) {
            out[i] = (short) (mix[i] / peak * LOUD * Short.MAX_VALUE);
        }
        return out;
    }

    /** {@code n} beeps of {@code hz}, each {@code len} s, {@code gap} s apart. */
    private static short[] beeps(double hz, double len, int n, double gap) {
        int one = (int) (len * RATE);
        int step = one + (int) (gap * RATE);
        short[] out = new short[step * (n - 1) + one];
        int fade = (int) (FADE_S * RATE);
        for (int b = 0; b < n; b++) {
            for (int i = 0; i < one; i++) {
                double env = Math.min(1.0, Math.min(i, one - 1 - i) / (double) fade);
                double v = Math.sin(2 * Math.PI * hz * i / RATE) * env * LOUD;
                out[b * step + i] = (short) (v * Short.MAX_VALUE);
            }
        }
        return out;
    }

    /** The tones' and the voice's: the media volume, as {@code content}. */
    private static AudioAttributes attributes(int content) {
        return new AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(content)
                .build();
    }

    /** A static track holding {@code samples}, or null if it can't be had. */
    private static AudioTrack make(short[] samples) {
        AudioTrack track = new AudioTrack.Builder()
                .setAudioAttributes(attributes(AudioAttributes.CONTENT_TYPE_SONIFICATION))
                .setAudioFormat(new AudioFormat.Builder()
                        .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                        .setSampleRate(RATE)
                        .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
                        .build())
                .setTransferMode(AudioTrack.MODE_STATIC)
                .setBufferSizeInBytes(samples.length * 2)
                .build();
        track.write(samples, 0, samples.length);
        if (track.getState() != AudioTrack.STATE_INITIALIZED) {
            Log.w(TAG, "beep: no audio track");
            track.release();
            return null;
        }
        return track;
    }
}
