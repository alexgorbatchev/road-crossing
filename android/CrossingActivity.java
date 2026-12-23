package dev.gpui.mobile;

import android.annotation.TargetApi;
import android.content.pm.ActivityInfo;
import android.content.res.Configuration;
import android.graphics.Rect;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.view.DisplayCutout;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowManager.LayoutParams;

import java.util.Collections;

/** Preserve pointer IDs and the timestamps Android supplied, including
 * historical samples batched by the input dispatcher. */
public final class CrossingActivity extends GpuiInputActivity {
    private static native void event(int action, int pointer, float x, float y, long time, long age);

    // The activity's own size can already be letterboxed and excludes
    // system bars. Use the full display to lift the portrait restriction
    // on unfold. Rust checks the actual window before offering two-player modes.
    private void updateOrientation(Configuration config) {
        int width = config.screenWidthDp;
        int height = config.screenHeightDp;
        float density = 1;
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Rect bounds = getWindowManager().getMaximumWindowMetrics().getBounds();
            width = bounds.width();
            height = bounds.height();
            density = getResources().getDisplayMetrics().density;
        }
        int shortSide = Math.min(width, height);
        int longSide = Math.max(width, height);
        int orientation = shortSide >= 600 * density && shortSide * 4 >= longSide * 3
                ? ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
                : ActivityInfo.SCREEN_ORIENTATION_PORTRAIT;
        if (getRequestedOrientation() != orientation) setRequestedOrientation(orientation);
    }

    @Override public void onConfigurationChanged(Configuration config) {
        super.onConfigurationChanged(config);
        updateOrientation(config);
    }

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        updateOrientation(getResources().getConfiguration());
        // Route touches through the Activity instead of NativeActivity's
        // mouse emulation, which drops pointer identity and cancellation.
        getWindow().takeInputQueue(null);
        // Keep a single full-height surface even when the camera cutout
        // extends beyond the status bar. Only the controls need padding.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            LayoutParams params = getWindow().getAttributes();
            params.layoutInDisplayCutoutMode = Build.VERSION.SDK_INT >= Build.VERSION_CODES.R
                    ? LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
                    : LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
            getWindow().setAttributes(params);
        }
        getWindow().getDecorView().setOnApplyWindowInsetsListener((view, insets) -> {
            float density = getResources().getDisplayMetrics().density;
            int top = insets.getSystemWindowInsetTop();
            int bottom = insets.getSystemWindowInsetBottom();
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                DisplayCutout cutout = insets.getDisplayCutout();
                if (cutout != null) {
                    top = Math.max(top, cutout.getSafeInsetTop());
                    bottom = Math.max(bottom, cutout.getSafeInsetBottom());
                }
            }
            event(7, -1, top/density, bottom/density, SystemClock.uptimeMillis(), 0);
            return view.onApplyWindowInsets(insets);
        });
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            getWindow().getDecorView().addOnLayoutChangeListener(
                    (view, l, t, r, b, ol, ot, or, ob) -> keepEdgeSwipes(view));
        }
    }

    /** Hops start at the edges too. Android gives apps 200 dp of each side
     * edge, so take the part under the player's thumbs. */
    @TargetApi(Build.VERSION_CODES.Q)
    private void keepEdgeSwipes(View view) {
        int height = Math.round(200 * getResources().getDisplayMetrics().density);
        int top = Math.min(view.getHeight() * 3 / 5, Math.max(0, view.getHeight() - height));
        view.setSystemGestureExclusionRects(Collections.singletonList(
                new Rect(0, top, view.getWidth(), top + height)));
    }

    private void point(int action, int id, float x, float y, long time) {
        float scale = getResources().getDisplayMetrics().density;
        event(action, id, x/scale, y/scale, time, SystemClock.uptimeMillis()-time);
    }

    @Override public boolean dispatchTouchEvent(MotionEvent e) {
        int action = e.getActionMasked();
        if (action == MotionEvent.ACTION_CANCEL) {
            point(action, -1, 0, 0, e.getEventTime());
            return true;
        }
        if (action != MotionEvent.ACTION_DOWN && action != MotionEvent.ACTION_UP
                && action != MotionEvent.ACTION_MOVE && action != MotionEvent.ACTION_POINTER_DOWN
                && action != MotionEvent.ACTION_POINTER_UP) {
            return super.dispatchTouchEvent(e);
        }
        // A pointer's array index can change when another finger lifts.
        // Send each sample in timestamp order and let Rust own the gesture.
        for (int h = 0; h < e.getHistorySize(); h++) {
            for (int i = 0; i < e.getPointerCount(); i++) {
                point(MotionEvent.ACTION_MOVE, e.getPointerId(i), e.getHistoricalX(i, h),
                        e.getHistoricalY(i, h), e.getHistoricalEventTime(h));
            }
        }
        if (action == MotionEvent.ACTION_MOVE) {
            for (int i = 0; i < e.getPointerCount(); i++) {
                point(action, e.getPointerId(i), e.getX(i), e.getY(i), e.getEventTime());
            }
        } else {
            int i = e.getActionIndex();
            // 5..7 are lifecycle and inset messages in the native bridge.
            if (action == MotionEvent.ACTION_POINTER_DOWN) action = 8;
            if (action == MotionEvent.ACTION_POINTER_UP) action = MotionEvent.ACTION_UP;
            point(action, e.getPointerId(i), e.getX(i), e.getY(i), e.getEventTime());
        }
        return true;
    }

    private void signal(int action) {
        event(action, -1, 0, 0, SystemClock.uptimeMillis(), 0);
    }

    @Override public boolean dispatchKeyEvent(KeyEvent e) {
        // Swiping to hop triggers Back by accident. Every screen has its own
        // way out, and the pause menu has Exit.
        return e.getKeyCode() == KeyEvent.KEYCODE_BACK || super.dispatchKeyEvent(e);
    }

    @Override public void onWindowFocusChanged(boolean focused) {
        signal(focused ? 6 : 5);
        super.onWindowFocusChanged(focused);
    }

    @Override protected void onResume() {
        super.onResume();
        // Reopening a singleTask activity can pause and resume it without
        // a window focus change. Re-enable input, leaving play paused.
        if (hasWindowFocus()) signal(6);
    }

    @Override protected void onPause() {
        signal(5);
        super.onPause();
    }
}
