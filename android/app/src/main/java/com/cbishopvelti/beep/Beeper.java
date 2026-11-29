package com.cbishopvelti.beep;

import android.app.Activity;
import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioManager;
import android.media.AudioTrack;
import android.util.Log;
import android.view.WindowManager;

/**
 * The phone's test, for src/platform/android.rs: the cues it plays
 * ({@link #play}) and the screen kept on while it runs ({@link #screen}).
 *
 * Each cue's tone is made once, the first time it's played, into a static
 * AudioTrack on the media volume (no permission needed), and kept until the
 * test is over. Playing one rewinds only its own track, so a cue cuts its
 * own last one short and never another's: the police roles' bell, which
 * comes with a shuttle's or a level's beeps, rings over them, and its
 * samples start with silence so it's heard after them.
 * The Rust side decides when: a cue that's late is never played.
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

    /** By cue: 0 a countdown tick, 1 a shuttle, 2 a level, 3 the end, 4 a role's bell. */
    private static final AudioTrack[] TRACKS = new AudioTrack[5];
    /** What {@link #screen} was last told. */
    private static boolean kept;

    /** Plays cue {@code cue} (as {@code crate::run::Cue}, in that order). */
    public static synchronized void play(int cue) {
        if (cue < 0 || cue >= TRACKS.length) {
            return;
        }
        try {
            AudioTrack track = TRACKS[cue];
            if (track == null) {
                track = make(tone(cue));
                if (track == null) {
                    return;
                }
                TRACKS[cue] = track;
            } else {
                track.stop();
                track.reloadStaticData();
            }
            track.play();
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
     * Keeps the screen on (a test is counting down or running), or lets it
     * go off again and, a little later (the end's tone has played), lets the
     * tones go. While on, the volume keys set the media volume, which the
     * cues play on.
     */
    public static void screen(final Activity activity, final boolean on) {
        synchronized (Beeper.class) {
            kept = on;
        }
        activity.runOnUiThread(() -> {
            if (on) {
                activity.getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                activity.setVolumeControlStream(AudioManager.STREAM_MUSIC);
            } else {
                activity.getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                activity.setVolumeControlStream(AudioManager.USE_DEFAULT_STREAM_TYPE);
                activity.getWindow().getDecorView().postDelayed(Beeper::release, RELEASE_MS);
            }
        });
    }

    /** Lets the tones go, unless a test has started again since. */
    private static synchronized void release() {
        if (kept) {
            return;
        }
        for (int i = 0; i < TRACKS.length; i++) {
            if (TRACKS[i] != null) {
                TRACKS[i].release();
                TRACKS[i] = null;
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
                return bell();
            default: // The end: one long, lower.
                return beeps(740, 0.9, 1, 0);
        }
    }

    /**
     * The police roles' bell: after {@link #BELL_AFTER_S} of silence, two
     * rising notes, each struck (a fast rise) and dying away, with a quiet
     * partial {@link #BELL_PARTIAL} times its pitch that dies faster, so it
     * rings like a bell rather than beeps.
     */
    private static short[] bell() {
        int lead = (int) (BELL_AFTER_S * RATE);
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

    /** A static track holding {@code samples}, or null if it can't be had. */
    private static AudioTrack make(short[] samples) {
        AudioTrack track = new AudioTrack.Builder()
                .setAudioAttributes(new AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_MEDIA)
                        .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                        .build())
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
