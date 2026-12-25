package io.github.hearth_console.hearth_cinema;

import android.os.Bundle;
import android.system.ErrnoException;
import android.system.Os;
import android.util.Base64;
import android.util.Log;
import android.view.InputDevice;
import android.view.KeyEvent;

import io.github.hearth_console.kit.Stage;

import org.qtproject.qt.android.bindings.QtActivity;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.KeyStore;
import java.util.Collections;

/** The only screen, which Qt draws. */
public final class CinemaActivity extends QtActivity {
    private static final String TAG = "HearthCinema";

    private Drives drives;

    @Override
    public void onCreate(Bundle state) {
        try {
            final File authorities = new File(getNoBackupFilesDir(), "authorities.pem");
            writeAuthorities(authorities);
            // Where the libraries look for them.
            Os.setenv("SSL_CERT_FILE", authorities.getPath(), true);
        } catch (IOException | GeneralSecurityException | ErrnoException error) {
            Log.e(TAG, "no server can be trusted", error);
        }
        // Before Qt, which starts what asks for them.
        drives = new Drives(this);
        Stage.prepare(this);
        super.onCreate(state);
    }

    @Override
    protected void onResume() {
        super.onResume();
        drives.resume();
    }

    @Override
    protected void onDestroy() {
        drives.close();
        super.onDestroy();
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] permissions, int[] answers) {
        if (!drives.takeAnswer(request, answers)) {
            super.onRequestPermissionsResult(request, permissions, answers);
        }
    }

    /** For {@code cpp/drives_android.cpp}. */
    Drives drives() {
        return drives;
    }

    /** Before Qt, which does not know the buttons of a controller. */
    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        final InputDevice device = event.getDevice();
        final boolean isController = event.isFromSource(InputDevice.SOURCE_GAMEPAD)
                || event.isFromSource(InputDevice.SOURCE_JOYSTICK);
        final boolean isTaken = take(
                event.getKeyCode(),
                event.getAction() == KeyEvent.ACTION_DOWN,
                event.getRepeatCount() > 0,
                event.getDeviceId(),
                isController,
                device != null ? device.getVendorId() : 0,
                device != null ? device.getProductId() : 0);
        return isTaken || super.dispatchKeyEvent(event);
    }

    /** The certificate authorities of the system, and those that its owner added. */
    private static void writeAuthorities(File file) throws IOException, GeneralSecurityException {
        final KeyStore store = KeyStore.getInstance("AndroidCAStore");
        store.load(null);
        try (OutputStream out = new FileOutputStream(file)) {
            for (String name : Collections.list(store.aliases())) {
                final byte[] certificate = store.getCertificate(name).getEncoded();
                final String text = "-----BEGIN CERTIFICATE-----\n"
                        + Base64.encodeToString(certificate, Base64.DEFAULT)
                        + "-----END CERTIFICATE-----\n";
                out.write(text.getBytes(StandardCharsets.US_ASCII));
            }
        }
    }

    /** Whether the key does something: see {@code src/bridge/android.rs}. */
    private static native boolean take(
            int code, boolean isDown, boolean repeats, int device, boolean isController, int vendor, int product);
}
