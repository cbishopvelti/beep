package com.cbishopvelti.beep;

import com.google.android.gms.tasks.OnSuccessListener;
import com.google.mlkit.vision.barcode.common.Barcode;

/**
 * Hands a QR code from Google's code scanner to Rust (scan_qr in
 * src/platform/android.rs), for the Server card in Technical settings.
 */
public final class ScanStub implements OnSuccessListener<Barcode> {
    static {
        System.loadLibrary("beep_android");
    }

    private native void nativeScanned(String raw);

    @Override
    public void onSuccess(Barcode barcode) {
        String raw = barcode.getRawValue();
        if (raw != null) {
            nativeScanned(raw);
        }
    }
}
