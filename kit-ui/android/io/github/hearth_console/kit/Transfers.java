package io.github.hearth_console.kit;

import android.app.Activity;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.job.JobInfo;
import android.app.job.JobScheduler;
import android.content.BroadcastReceiver;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.os.Build;
import android.util.Log;

/**
 * Keeps the application copying while it is not shown, and says so: with a job
 * that the user asked for, or before Android 14 with a service.
 *
 * <p>The system may start either in a process that has no screen.
 */
public final class Transfers {
    private static final String TAG = "Hearth";

    /** Of the job and of the notification. */
    static final int ID = 1;

    private static final String CHANNEL = "downloads";

    /** The numbers are those of {@code kit-ui/src/transfers.rs}. */
    private static final int COPYING = 0;

    private static final int WAITING_FOR_WIFI = 2;

    private static boolean isLoaded;
    private static boolean hasAsked;

    private Transfers() {}

    /** Loads what copies, in a process where Qt may never start. */
    static synchronized boolean load(Context context) {
        if (isLoaded) {
            return true;
        }
        Environment.prepare(context);
        try {
            final ComponentName launched =
                    context.getPackageManager().getLaunchIntentForPackage(context.getPackageName()).getComponent();
            final String library = context.getPackageManager()
                    .getActivityInfo(launched, PackageManager.GET_META_DATA)
                    .metaData
                    .getString("android.app.lib_name");
            loadLibrary(library);
        } catch (PackageManager.NameNotFoundException | UnsatisfiedLinkError error) {
            Log.e(TAG, "nothing can be copied", error);
            return false;
        }
        Connection.follow(context);
        prepare();
        isLoaded = true;
        return true;
    }

    /** Qt names its libraries after the architecture that they are for. */
    private static void loadLibrary(String name) {
        UnsatisfiedLinkError failure = null;
        for (String abi : Build.SUPPORTED_ABIS) {
            try {
                System.loadLibrary(name + "_" + abi);
                return;
            } catch (UnsatisfiedLinkError error) {
                failure = error;
            }
        }
        throw failure;
    }

    /**
     * For {@code kit-ui/cpp/transfers_android.cpp}, on the thread of the activity:
     * there is something to copy.
     */
    static void keep(Activity activity, boolean allowsMetered) {
        if (!load(activity)) {
            return;
        }
        askToNotify(activity);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            schedule(activity, allowsMetered);
            return;
        }
        try {
            activity.startForegroundService(new Intent(activity, TransferService.class));
        } catch (IllegalStateException error) {
            // Not from the background: the service of before still runs, or the
            // next time the application is shown starts it.
            Log.i(TAG, "the copies go on once the application is shown", error);
        }
    }

    private static void schedule(Context context, boolean allowsMetered) {
        final JobScheduler jobs = context.getSystemService(JobScheduler.class);
        final int network = allowsMetered ? JobInfo.NETWORK_TYPE_ANY : JobInfo.NETWORK_TYPE_UNMETERED;
        final JobInfo pending = jobs.getPendingJob(ID);
        if (pending != null && pending.getNetworkType() == network) {
            return;
        }
        final JobInfo job = new JobInfo.Builder(ID, new ComponentName(context, TransferJob.class))
                .setUserInitiated(true)
                .setRequiredNetworkType(network)
                .build();
        if (jobs.schedule(job) != JobScheduler.RESULT_SUCCESS) {
            Log.i(TAG, "the copies go on once the application is shown");
        }
    }

    private static void askToNotify(Activity activity) {
        final String permission = "android.permission.POST_NOTIFICATIONS";
        if (hasAsked
                || Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU
                || activity.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED) {
            return;
        }
        hasAsked = true;
        activity.requestPermissions(new String[] {permission}, ID);
    }

    /** What is being copied, as a notification; {@code null} once nothing is left. */
    static Notification notification(Context context) {
        final String told = describe();
        return told == null ? null : build(context, told.split("\t", 4));
    }

    /** Before anything is known of it. */
    static Notification starting(Context context) {
        return build(context, new String[] {"1", "0", "0", ""});
    }

    /** {@code told}: state, percent, how many are left, name. */
    private static Notification build(Context context, String[] told) {
        final NotificationManager notifications = context.getSystemService(NotificationManager.class);
        notifications.createNotificationChannel(new NotificationChannel(
                CHANNEL, words(context, "downloads"), NotificationManager.IMPORTANCE_LOW));
        final int state = Integer.parseInt(told[0]);
        final int percent = Integer.parseInt(told[1]);
        final int left = Integer.parseInt(told[2]);
        final String name = told[3];
        final String said = words(
                context, state == COPYING ? "downloading" : state == WAITING_FOR_WIFI ? "waiting_for_wifi" : "waiting");
        final PendingIntent open = PendingIntent.getActivity(
                context,
                0,
                context.getPackageManager().getLaunchIntentForPackage(context.getPackageName()),
                PendingIntent.FLAG_IMMUTABLE);
        final PendingIntent cancel = PendingIntent.getBroadcast(
                context, 0, new Intent(context, Cancel.class), PendingIntent.FLAG_IMMUTABLE);
        final Notification.Builder notification = new Notification.Builder(context, CHANNEL)
                .setSmallIcon(android.R.drawable.stat_sys_download)
                .setContentTitle(name.isEmpty() ? words(context, "downloads") : name)
                .setContentText(said)
                .setContentIntent(open)
                .setOngoing(true)
                .setOnlyAlertOnce(true)
                .addAction(new Notification.Action.Builder(
                                null, words(context, left > 1 ? "cancel_all" : "cancel"), cancel)
                        .build());
        if (left > 1) {
            notification.setSubText(
                    context.getResources().getString(resource(context, "downloads_left"), left));
        }
        if (state == COPYING) {
            notification.setProgress(100, percent, false);
        }
        return notification.build();
    }

    /** Those of {@code packaging/android/common/res}, which each application holds. */
    private static String words(Context context, String name) {
        return context.getString(resource(context, name));
    }

    private static int resource(Context context, String name) {
        return context.getResources().getIdentifier(name, "string", context.getPackageName());
    }

    /** Hears the button of the notification. */
    public static final class Cancel extends BroadcastReceiver {
        @Override
        public void onReceive(Context context, Intent intent) {
            if (load(context)) {
                cancel();
            }
        }
    }

    /** See the library of the application. */
    private static native void prepare();

    /** See {@code kit-ui/src/transfers.rs}. */
    private static native String describe();

    private static native void cancel();
}
