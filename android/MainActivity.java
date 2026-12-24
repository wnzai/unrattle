package net.unrattle.playground;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.content.res.Configuration;
import android.graphics.Color;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.util.Base64;
import android.view.WindowInsetsController;
import android.webkit.*;
import android.widget.Toast;
import android.widget.FrameLayout;
import java.io.*;
import java.util.Collections;

public final class MainActivity extends Activity {
    private static final String ORIGIN = "https://appassets.androidplatform.net";
    private static final String RELEASES_URL = "https://github.com/wnzai/unrattle/releases/latest";
    private static final int OPEN = 1, SAVE = 2;
    private ValueCallback<Uri[]> chooser;
    private byte[] pending;
    private WebView web;

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        web = new WebView(this);
        FrameLayout frame = new FrameLayout(this);
        boolean night = (getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK)
                == Configuration.UI_MODE_NIGHT_YES;
        frame.setBackgroundColor(night ? Color.parseColor("#0b0b0e") : Color.parseColor("#f8fafc"));
        if (Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController ctrl = getWindow().getInsetsController();
            if (ctrl != null) {
                int mask = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS;
                ctrl.setSystemBarsAppearance(night ? 0 : mask, mask);
            }
        }
        frame.addView(web);
        setContentView(frame);
        frame.setOnApplyWindowInsetsListener((v, insets) -> {
            v.setPadding(insets.getSystemWindowInsetLeft(), insets.getSystemWindowInsetTop(),
                    insets.getSystemWindowInsetRight(), insets.getSystemWindowInsetBottom());
            return insets;
        });
        WebSettings settings = web.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        settings.setBlockNetworkLoads(true);
        web.setWebViewClient(new WebViewClient() {
            @Override public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest req) {
                return true;
            }

            @Override public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest req) {
                Uri uri = req.getUrl();
                String path = uri.getPath();
                if (uri.toString().startsWith(ORIGIN + "/") && path != null
                        && path.matches("/[a-zA-Z0-9_./-]+") && !path.contains("..")) {
                    String mime = path.endsWith(".js") ? "text/javascript" :
                        path.endsWith(".wasm") ? "application/wasm" :
                        path.endsWith(".css") ? "text/css" :
                        path.endsWith(".html") ? "text/html" :
                        path.endsWith(".svg") ? "image/svg+xml" :
                        path.endsWith(".webmanifest") ? "application/manifest+json" :
                        path.endsWith(".ico") ? "image/x-icon" :
                        path.endsWith(".png") ? "image/png" : "application/octet-stream";
                    try {
                        return new WebResourceResponse(mime, null, getAssets().open(path.substring(1)));
                    } catch (IOException ignored) {}
                }
                return new WebResourceResponse("text/plain", "UTF-8", 404, "Missing",
                    Collections.emptyMap(), new ByteArrayInputStream(new byte[0]));
            }
        });
        web.setWebChromeClient(new WebChromeClient() {
            @Override public boolean onShowFileChooser(WebView view, ValueCallback<Uri[]> callback,
                    FileChooserParams params) {
                if (chooser != null) chooser.onReceiveValue(null);
                chooser = callback;
                startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT)
                    .addCategory(Intent.CATEGORY_OPENABLE).setType("*/*"), OPEN);
                return true;
            }
        });
        web.addJavascriptInterface(new Export(), "UnRattleAndroid");
        web.loadUrl(ORIGIN + "/playground/index.html");
    }

    public final class Export {
        @JavascriptInterface public void save(String encoded) {
            if (encoded == null || encoded.length() > 16 * 1024 * 1024) return;
            final byte[] bytes = Base64.decode(encoded, Base64.DEFAULT);
            runOnUiThread(() -> {
                if (pending != null || isFinishing() || isDestroyed()) return;
                pending = bytes;
                startActivityForResult(new Intent(Intent.ACTION_CREATE_DOCUMENT)
                    .addCategory(Intent.CATEGORY_OPENABLE).setType("application/zip")
                    .putExtra(Intent.EXTRA_TITLE, "unrattle.zip"), SAVE);
            });
        }

        @JavascriptInterface public void openReleases() {
            runOnUiThread(() -> {
                if (isFinishing() || isDestroyed()) return;
                try {
                    startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(RELEASES_URL))
                        .addCategory(Intent.CATEGORY_BROWSABLE));
                } catch (ActivityNotFoundException e) {
                    Toast.makeText(MainActivity.this,
                        "No browser available. Visit github.com/wnzai/unrattle/releases",
                        Toast.LENGTH_LONG).show();
                }
            });
        }
    }

    @Override protected void onActivityResult(int code, int result, Intent data) {
        super.onActivityResult(code, result, data);
        Uri uri = result == RESULT_OK && data != null ? data.getData() : null;
        if (uri != null && !"content".equals(uri.getScheme())) uri = null;
        if (code == OPEN && chooser != null) {
            chooser.onReceiveValue(uri == null ? null : new Uri[]{uri});
            chooser = null;
        } else if (code == SAVE && pending != null) {
            byte[] bytes = pending;
            pending = null;
            if (uri == null) return;
            final Uri destination = uri;
            new Thread(() -> {
                try (OutputStream out = getContentResolver().openOutputStream(destination)) {
                    if (out == null) throw new IOException();
                    out.write(bytes);
                } catch (IOException | SecurityException e) {
                    runOnUiThread(() -> Toast.makeText(this, "ZIP export failed", Toast.LENGTH_LONG).show());
                }
            }).start();
        }
    }

    @Override protected void onDestroy() {
        web.destroy();
        super.onDestroy();
    }
}
