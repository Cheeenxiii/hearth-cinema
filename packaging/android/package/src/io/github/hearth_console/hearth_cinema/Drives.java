package io.github.hearth_console.hearth_cinema;

import android.Manifest;
import android.app.Activity;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.os.storage.StorageManager;
import android.os.storage.StorageVolume;
import android.provider.Settings;

import java.io.File;
import java.util.ArrayList;
import java.util.List;

/** The drives plugged into the television, which the viewer lets the application read. */
final class Drives {
    /** Of the permission, before Android 11. */
    private static final int REQUEST = 1;

    private final Activity activity;
    private final StorageManager storage;
    private final boolean couldBeRead;
    /** Told of the drives that every application sees. */
    private final BroadcastReceiver receiver = new BroadcastReceiver() {
        @Override
        public void onReceive(Context context, Intent intent) {
            changed();
        }
    };
    /** Told of all of them, since Android 11. */
    private StorageManager.StorageVolumeCallback callback;

    Drives(Activity activity) {
        this.activity = activity;
        storage = activity.getSystemService(StorageManager.class);
        couldBeRead = canBeRead();
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            callback = new StorageManager.StorageVolumeCallback() {
                @Override
                public void onStateChanged(StorageVolume volume) {
                    changed();
                }
            };
            storage.registerStorageVolumeCallback(activity.getMainExecutor(), callback);
        }
        final IntentFilter filter = new IntentFilter();
        filter.addAction(Intent.ACTION_MEDIA_MOUNTED);
        filter.addAction(Intent.ACTION_MEDIA_EJECT);
        filter.addAction(Intent.ACTION_MEDIA_UNMOUNTED);
        filter.addAction(Intent.ACTION_MEDIA_REMOVED);
        filter.addAction(Intent.ACTION_MEDIA_BAD_REMOVAL);
        filter.addDataScheme("file");
        activity.registerReceiver(receiver, filter);
    }

    void close() {
        activity.unregisterReceiver(receiver);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            storage.unregisterStorageVolumeCallback(callback);
        }
    }

    /** Where they are. */
    String[] plugged() {
        final List<String> paths = new ArrayList<>();
        for (StorageVolume volume : storage.getStorageVolumes()) {
            final String state = volume.getState();
            final boolean isMounted = state.equals(Environment.MEDIA_MOUNTED)
                    || state.equals(Environment.MEDIA_MOUNTED_READ_ONLY);
            final File directory = isMounted && volume.isRemovable() ? directory(volume) : null;
            if (directory != null) {
                paths.add(directory.getPath());
            }
        }
        return paths.toArray(new String[0]);
    }

    boolean canBeRead() {
        return Build.VERSION.SDK_INT >= Build.VERSION_CODES.R
                ? Environment.isExternalStorageManager()
                : activity.checkSelfPermission(Manifest.permission.READ_EXTERNAL_STORAGE)
                        == PackageManager.PERMISSION_GRANTED;
    }

    /** Some televisions have no page for it. */
    boolean canBeAskedFor() {
        return Build.VERSION.SDK_INT < Build.VERSION_CODES.R
                || page(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION)
                        .resolveActivity(activity.getPackageManager()) != null;
    }

    /** Has the system ask the viewer, or show them what they answered. */
    void ask() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            activity.startActivity(page(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION));
        } else if (canBeRead()) {
            activity.startActivity(page(Settings.ACTION_APPLICATION_DETAILS_SETTINGS));
        } else {
            activity.requestPermissions(new String[] {Manifest.permission.READ_EXTERNAL_STORAGE}, REQUEST);
        }
    }

    /** Whether it was the answer to {@link #ask}. */
    boolean takeAnswer(int request, int[] answers) {
        if (request != REQUEST) {
            return false;
        }
        final boolean isRefused = answers.length > 0 && answers[0] == PackageManager.PERMISSION_DENIED;
        if (isRefused && !activity.shouldShowRequestPermissionRationale(Manifest.permission.READ_EXTERNAL_STORAGE)) {
            // The viewer had told the system not to ask any more.
            activity.startActivity(page(Settings.ACTION_APPLICATION_DETAILS_SETTINGS));
        }
        return true;
    }

    /**
     * Starts the application again if the viewer has just let it read them: the
     * system gives the right to some of them to a process as it starts.
     */
    void resume() {
        if (couldBeRead || !canBeRead()) {
            return;
        }
        activity.startActivity(Intent.makeRestartActivityTask(activity.getComponentName()));
        Runtime.getRuntime().exit(0);
    }

    private Intent page(String action) {
        return new Intent(action, Uri.fromParts("package", activity.getPackageName(), null));
    }

    private static File directory(StorageVolume volume) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            return volume.getDirectory();
        }
        final File directory = new File("/storage", String.valueOf(volume.getUuid()));
        return directory.isDirectory() ? directory : null;
    }

    /** A drive has come or gone: see {@code src/bridge/android.rs}. */
    private static native void changed();
}
