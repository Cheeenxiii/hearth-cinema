package io.github.hearth_console.kit;

import android.app.Activity;
import android.app.PendingIntent;
import android.content.ActivityNotFoundException;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.IntentSender;
import android.content.pm.PackageInstaller;
import android.net.Uri;
import android.os.Build;
import android.provider.Settings;
import android.util.Log;

import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.UUID;

/** Has the system replace the application with a newer version: see {@code kit-ui/src/updates.rs}. */
final class Updates {
    private static final String TAG = "Hearth";
    /** Of a file that is copied, in bytes. */
    private static final int PART = 128 * 1024;

    private static boolean isShown;
    /** Shows what the system asks: it only lets the application that is shown do so. */
    private static Intent question;

    private Updates() {}

    /** Whether the user lets the application install. */
    static boolean mayInstall(Context context) {
        return context.getPackageManager().canRequestPackageInstalls();
    }

    /** Shows where the user lets it. */
    static void allow(Activity activity) {
        final Uri application = Uri.fromParts("package", activity.getPackageName(), null);
        try {
            activity.startActivity(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, application));
        } catch (ActivityNotFoundException missing) {
            // Some televisions have no page for each application.
            activity.startActivity(new Intent(Settings.ACTION_SECURITY_SETTINGS));
        }
    }

    static void resume(Activity activity) {
        isShown = true;
        resumed(mayInstall(activity));
        ask(activity);
    }

    static void pause() {
        isShown = false;
    }

    private static void ask(Activity activity) {
        if (isShown && question != null) {
            activity.startActivity(question);
            question = null;
        }
    }

    /**
     * Gives the file to the system, which asks the user. It refuses one of
     * another application, or that another key signed.
     */
    static void install(Activity activity, String path) {
        final PackageInstaller installer = activity.getPackageManager().getPackageInstaller();
        final File file = new File(path);
        final PackageInstaller.SessionParams asked =
                new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        asked.setAppPackageName(activity.getPackageName());
        asked.setSize(file.length());
        try {
            final int id = installer.createSession(asked);
            try (PackageInstaller.Session session = installer.openSession(id)) {
                copy(file, session);
                session.commit(answers(activity, id));
            } catch (IOException | RuntimeException error) {
                installer.abandonSession(id);
                throw error;
            }
        } catch (IOException | RuntimeException error) {
            Log.e(TAG, "the update cannot be installed", error);
            stopped(false);
        }
    }

    private static void copy(File file, PackageInstaller.Session session) throws IOException {
        try (InputStream from = new FileInputStream(file);
                OutputStream to = session.openWrite("update", 0, file.length())) {
            final byte[] part = new byte[PART];
            for (int read = from.read(part); read >= 0; read = from.read(part)) {
                to.write(part, 0, read);
            }
            session.fsync(to);
        }
    }

    /** Where the system says what becomes of the session. */
    private static IntentSender answers(Activity activity, int id) {
        // Before Android 13, any application can answer to a name that it knows.
        final String action = UUID.randomUUID().toString();
        final BroadcastReceiver receiver = new BroadcastReceiver() {
            @Override
            public void onReceive(Context context, Intent answer) {
                final int status = answer.getIntExtra(
                        PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
                if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
                    question = answer.getParcelableExtra(Intent.EXTRA_INTENT);
                    ask(activity);
                    return;
                }
                context.unregisterReceiver(this);
                if (status != PackageInstaller.STATUS_SUCCESS) {
                    Log.w(TAG, "the update is not installed: "
                            + answer.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE));
                    stopped(status == PackageInstaller.STATUS_FAILURE_ABORTED);
                }
            }
        };
        final Context context = activity.getApplicationContext();
        final IntentFilter filter = new IntentFilter(action);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            context.registerReceiver(receiver, filter, Context.RECEIVER_NOT_EXPORTED);
        } else {
            context.registerReceiver(receiver, filter);
        }
        // The system adds its answer to it.
        final int isMutable = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S ? PendingIntent.FLAG_MUTABLE : 0;
        return PendingIntent.getBroadcast(context, id,
                new Intent(action).setPackage(activity.getPackageName()),
                PendingIntent.FLAG_UPDATE_CURRENT | isMutable).getIntentSender();
    }

    private static native void resumed(boolean mayInstall);

    /** The update is not installed: whether the user chose it. */
    private static native void stopped(boolean isChosen);
}
