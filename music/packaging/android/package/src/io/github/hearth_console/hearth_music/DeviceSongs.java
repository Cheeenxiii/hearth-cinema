package io.github.hearth_console.hearth_music;

import android.Manifest;
import android.app.Activity;
import android.app.Application;
import android.content.ContentResolver;
import android.content.ContentUris;
import android.database.ContentObserver;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.os.Handler;
import android.os.Looper;
import android.provider.MediaStore;
import android.util.Size;

import io.github.hearth_console.kit.HearthActivity;
import io.github.hearth_console.kit.Permission;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;

/**
 * The songs that Android knows, those of the device itself and of its card, which its
 * owner lets the application read. For {@code music/cpp/device_android.cpp}, from any
 * thread.
 */
final class DeviceSongs {
    /** Of the covers, out of 100. */
    private static final int QUALITY = 90;

    private static DeviceSongs opened;

    private final ContentResolver resolver;
    private final Permission permission;

    private DeviceSongs(HearthActivity activity) {
        resolver = activity.getContentResolver();
        permission = activity.permission(Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU
                ? Manifest.permission.READ_MEDIA_AUDIO
                : Manifest.permission.READ_EXTERNAL_STORAGE);
        final ContentObserver observer = new ContentObserver(new Handler(Looper.getMainLooper())) {
            @Override
            public void onChange(boolean isOfItself) {
                changed();
            }
        };
        resolver.registerContentObserver(MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, true, observer);
        activity.getApplication().registerActivityLifecycleCallbacks(new Return());
    }

    static synchronized DeviceSongs of(HearthActivity activity) {
        if (opened == null) {
            opened = new DeviceSongs(activity);
        }
        return opened;
    }

    void ask() {
        permission.ask();
    }

    /**
     * All of them, as `Entry` of {@code music/src/device.rs} reads them. Null when the
     * application may not know them, or when Android does not tell.
     */
    String read() throws JSONException {
        if (!mayRead()) {
            return null;
        }
        final List<String> columns = new ArrayList<>(List.of(
                MediaStore.Audio.Media.DATA,
                MediaStore.Audio.Media.TITLE,
                MediaStore.Audio.Media.ARTIST,
                MediaStore.Audio.Media.ALBUM,
                MediaStore.Audio.Media.TRACK,
                MediaStore.Audio.Media.YEAR,
                MediaStore.Audio.Media.DURATION,
                MediaStore.Audio.Media.SIZE,
                MediaStore.Audio.Media.DATE_ADDED));
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            columns.add(MediaStore.Audio.Media.ALBUM_ARTIST);
            columns.add(MediaStore.Audio.Media.GENRE);
        }
        final JSONArray songs = new JSONArray();
        try (Cursor cursor = resolver.query(
                MediaStore.Audio.Media.EXTERNAL_CONTENT_URI,
                columns.toArray(new String[0]),
                MediaStore.Audio.Media.IS_MUSIC + " != 0",
                null,
                null)) {
            if (cursor == null) {
                return null;
            }
            while (cursor.moveToNext()) {
                final JSONObject song = new JSONObject();
                for (int column = 0; column < cursor.getColumnCount(); ++column) {
                    song.put(cursor.getColumnName(column), cursor.isNull(column) ? null : value(cursor, column));
                }
                songs.put(song);
            }
        }
        return songs.toString();
    }

    /**
     * The cover that Android has for the song in this file, which it may have found
     * beside it. Null when it has none, or is older than version 10: the application
     * then sees what is beside the song.
     */
    byte[] cover(String path, int width) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) {
            return null;
        }
        try (Cursor cursor = resolver.query(
                MediaStore.Audio.Media.EXTERNAL_CONTENT_URI,
                new String[] {MediaStore.Audio.Media._ID},
                MediaStore.Audio.Media.DATA + " = ?",
                new String[] {path},
                null)) {
            if (cursor == null || !cursor.moveToFirst()) {
                return null;
            }
            final Uri song = ContentUris.withAppendedId(
                    MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, cursor.getLong(0));
            final Bitmap cover = resolver.loadThumbnail(song, new Size(width, width), null);
            final ByteArrayOutputStream file = new ByteArrayOutputStream();
            cover.compress(Bitmap.CompressFormat.JPEG, QUALITY, file);
            return file.toByteArray();
        } catch (IOException error) {
            // It says so when there is no cover.
            return null;
        }
    }

    private static Object value(Cursor cursor, int column) {
        return cursor.getType(column) == Cursor.FIELD_TYPE_INTEGER
                ? (Object) cursor.getLong(column)
                : cursor.getString(column);
    }

    private boolean mayRead() {
        return permission.isGiven()
                || (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R && Environment.isExternalStorageManager());
    }

    /** What they are, or whether they may be read, has changed: see {@code music/src/bridge/device.rs}. */
    private static native void changed();

    /** The owner of the device may come back from its settings with another answer. */
    private static final class Return implements Application.ActivityLifecycleCallbacks {
        @Override
        public void onActivityResumed(Activity activity) {
            changed();
        }

        @Override
        public void onActivityCreated(Activity activity, Bundle state) {}

        @Override
        public void onActivityStarted(Activity activity) {}

        @Override
        public void onActivityPaused(Activity activity) {}

        @Override
        public void onActivityStopped(Activity activity) {}

        @Override
        public void onActivitySaveInstanceState(Activity activity, Bundle state) {}

        @Override
        public void onActivityDestroyed(Activity activity) {}
    }
}
