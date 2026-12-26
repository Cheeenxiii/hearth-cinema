package io.github.hearth_console.kit;

import android.app.Notification;
import android.app.NotificationManager;
import android.app.job.JobParameters;
import android.app.job.JobService;
import android.os.Handler;
import android.os.Looper;

/** The job that the user asked for, from Android 14 on: see {@link Transfers}. */
public final class TransferJob extends JobService {
    private final Handler handler = new Handler(Looper.getMainLooper());

    private Runnable watch;

    @Override
    public boolean onStartJob(JobParameters job) {
        if (!Transfers.load(this)) {
            return false;
        }
        setNotification(job, Transfers.ID, Transfers.starting(this), JOB_END_NOTIFICATION_POLICY_REMOVE);
        final NotificationManager notifications = getSystemService(NotificationManager.class);
        watch = new Runnable() {
            @Override
            public void run() {
                final Notification told = Transfers.notification(TransferJob.this);
                if (told == null) {
                    jobFinished(job, false);
                    return;
                }
                notifications.notify(Transfers.ID, told);
                handler.postDelayed(this, 1000);
            }
        };
        handler.postDelayed(watch, 1000);
        return true;
    }

    /** The system takes the job back, as when the network changes: it comes again. */
    @Override
    public boolean onStopJob(JobParameters job) {
        handler.removeCallbacks(watch);
        return Transfers.notification(this) != null;
    }
}
