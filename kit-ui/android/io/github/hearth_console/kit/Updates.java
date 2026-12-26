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
    /** What the system asks: only an application that is shown can show it. */
    private static Intent question;
    private static int questionSession;
    private static final int NONE = -1;
    /** The session under way: the answers for the others do not matter. */
    private static volatile int session = NONE;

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
        resumed();
        ask(activity);
    }

    static void pause() {
        isShown = false;
    }

    private static void ask(Activity activity) {
        if (!isShown || question == null) {
            return;
        }
        if (awaitsQuestion()) {
            activity.startActivity(question);
        } else {
            abandon(activity.getPackageManager().getPackageInstaller(), questionSession);
        }
        question = null;
    }

    private static void abandon(PackageInstaller installer, int session) {
        try {
            installer.abandonSession(session);
        } catch (SecurityException ended) {
            Log.i(TAG, "the session has ended already", ended);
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
        final Answers answers = new Answers(activity);
        session = NONE;
        try {
            // The system keeps the files of those that nobody ended.
            for (PackageInstaller.SessionInfo old : installer.getMySessions()) {
                abandon(installer, old.getSessionId());
            }
            session = installer.createSession(asked);
            try (PackageInstaller.Session open = installer.openSession(session)) {
                copy(file, open);
                open.commit(answers.listen(session));
            }
        } catch (IOException | RuntimeException error) {
            Log.e(TAG, "the update cannot be installed", error);
            answers.close();
            if (session != NONE) {
                abandon(installer, session);
            }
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

    /** Hears what becomes of a session. */
    private static final class Answers extends BroadcastReceiver {
        private final Activity activity;
        private boolean isListening;

        Answers(Activity activity) {
            this.activity = activity;
        }

        IntentSender listen(int session) {
            // Before Android 13, any application can answer to a name that it knows.
            final String action = UUID.randomUUID().toString();
            final Context context = activity.getApplicationContext();
            final IntentFilter filter = new IntentFilter(action);
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                context.registerReceiver(this, filter, Context.RECEIVER_NOT_EXPORTED);
            } else {
                context.registerReceiver(this, filter);
            }
            isListening = true;
            // The system adds its answer to it.
            final int isMutable =
                    Build.VERSION.SDK_INT >= Build.VERSION_CODES.S ? PendingIntent.FLAG_MUTABLE : 0;
            return PendingIntent.getBroadcast(context, session,
                    new Intent(action).setPackage(activity.getPackageName()),
                    PendingIntent.FLAG_UPDATE_CURRENT | isMutable).getIntentSender();
        }

        void close() {
            if (isListening) {
                activity.getApplicationContext().unregisterReceiver(this);
                isListening = false;
            }
        }

        @Override
        public void onReceive(Context context, Intent answer) {
            final int answered = answer.getIntExtra(PackageInstaller.EXTRA_SESSION_ID, NONE);
            final boolean isCurrent = answered != NONE && answered == session;
            final int status = answer.getIntExtra(
                    PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
            if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
                if (isCurrent) {
                    question = answer.getParcelableExtra(Intent.EXTRA_INTENT);
                    questionSession = answered;
                    ask(activity);
                }
                return;
            }
            close();
            if (isCurrent && status != PackageInstaller.STATUS_SUCCESS) {
                Log.w(TAG, "the update is not installed: "
                        + answer.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE));
                stopped(status == PackageInstaller.STATUS_FAILURE_ABORTED);
            }
        }
    }

    private static native void resumed();

    /** Whether the user still waits for what the system asks. */
    private static native boolean awaitsQuestion();

    /** The update is not installed: whether the user chose it. */
    private static native void stopped(boolean isChosen);
}
