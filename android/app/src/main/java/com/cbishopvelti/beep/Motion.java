package com.cbishopvelti.beep;

import android.content.Context;
import android.hardware.Sensor;
import android.hardware.SensorEvent;
import android.hardware.SensorEventListener;
import android.hardware.SensorManager;
import android.os.SystemClock;
import android.util.Log;

/**
 * The phone's motion sensors, for src/platform/android.rs: its turn
 * detection on a test it runs alone (src/turns.rs). {@link #start} listens
 * to the orientation (the game rotation vector, gyro and accelerometer,
 * which a steel frame nearby doesn't upset; the rotation vector, with the
 * compass, if there's no gyro) and the accelerometer, about 50 times a
 * second; {@link #take}, from the UI's frame, hands over what came since.
 * The readings are kept here until then, the newest {@link #MAX} (a few
 * seconds' worth) if the frames stop (the app off screen).
 */
public final class Motion {
    private Motion() {}

    private static final String TAG = "beep";
    /** Numbers a reading: when (s), its kind (0 orientation, 1 accelerometer), 4 values. */
    private static final int ONE = 6;
    /** Readings kept at most. */
    private static final int MAX = 1000;

    private static SensorManager manager;
    private static final double[] READINGS = new double[MAX * ONE];
    private static int count;

    private static final SensorEventListener LISTENER = new SensorEventListener() {
        @Override
        public void onSensorChanged(SensorEvent e) {
            int type = e.sensor.getType();
            float[] v = e.values;
            synchronized (Motion.class) {
                if (manager == null) {
                    return;
                }
                if (count == MAX) {
                    System.arraycopy(READINGS, ONE, READINGS, 0, (MAX - 1) * ONE);
                    count--;
                }
                int i = count * ONE;
                READINGS[i] = e.timestamp / 1e9;
                if (type == Sensor.TYPE_ACCELEROMETER) {
                    READINGS[i + 1] = 1;
                    READINGS[i + 2] = v[0];
                    READINGS[i + 3] = v[1];
                    READINGS[i + 4] = v[2];
                    READINGS[i + 5] = 0;
                } else {
                    // x, y, z, and w (cos(angle / 2)), which older phones leave out.
                    double x = v[0], y = v[1], z = v[2];
                    double w = v.length > 3 ? v[3] : Math.sqrt(Math.max(0, 1 - x * x - y * y - z * z));
                    READINGS[i + 1] = 0;
                    READINGS[i + 2] = x;
                    READINGS[i + 3] = y;
                    READINGS[i + 4] = z;
                    READINGS[i + 5] = w;
                }
                count++;
            }
        }

        @Override
        public void onAccuracyChanged(Sensor sensor, int accuracy) {}
    };

    /** Starts listening, if it isn't already. */
    public static synchronized void start(Context context) {
        if (manager != null) {
            return;
        }
        SensorManager m = (SensorManager) context.getSystemService(Context.SENSOR_SERVICE);
        if (m == null) {
            Log.w(TAG, "motion: no sensor service");
            return;
        }
        Sensor turn = m.getDefaultSensor(Sensor.TYPE_GAME_ROTATION_VECTOR);
        if (turn == null) {
            turn = m.getDefaultSensor(Sensor.TYPE_ROTATION_VECTOR);
        }
        Sensor accel = m.getDefaultSensor(Sensor.TYPE_ACCELEROMETER);
        if (turn == null || accel == null) {
            Log.w(TAG, "motion: no " + (turn == null ? "orientation" : "accelerometer"));
            return;
        }
        manager = m;
        count = 0;
        m.registerListener(LISTENER, turn, SensorManager.SENSOR_DELAY_GAME);
        m.registerListener(LISTENER, accel, SensorManager.SENSOR_DELAY_GAME);
        Log.i(TAG, "motion: " + turn.getName() + ", " + accel.getName());
    }

    /** Stops listening, and drops what's kept. */
    public static synchronized void stop() {
        if (manager != null) {
            manager.unregisterListener(LISTENER);
            manager = null;
        }
        count = 0;
    }

    /**
     * The readings since the last call: the clock now (as the readings',
     * {@link SystemClock#elapsedRealtimeNanos}, in s), then {@link #ONE}
     * numbers each; null with none.
     */
    public static synchronized double[] take() {
        if (count == 0) {
            return null;
        }
        double[] out = new double[1 + count * ONE];
        out[0] = SystemClock.elapsedRealtimeNanos() / 1e9;
        System.arraycopy(READINGS, 0, out, 1, count * ONE);
        count = 0;
        return out;
    }
}
