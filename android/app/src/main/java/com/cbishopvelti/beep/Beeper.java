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
 * test is over. Playing one rewinds it, so a cue cuts the one before short.
 * The Rust side decides when: a cue that's late is never played.
 */
public final class Beeper {
    private Beeper() {}

    private static final String TAG = "beep";
    private static final int RATE = 44100;
    /** Each tone fades in and out over this long, so it doesn't click. */
    private static final double FADE_S = 0.005;
    private static final double LOUD = 0.8;

    /** How long after the test the tones are let go: the end's has played. */
    private static final long RELEASE_MS = 3000;

    /** By cue: 0 a countdown tick, 1 a shuttle, 2 a level, 3 the end. */
    private static final AudioTrack[] TRACKS = new AudioTrack[4];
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
                return beeps(1000, 0.18, 2, 0.1);
            default: // The end: one long, lower.
                return beeps(740, 0.9, 1, 0);
        }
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
