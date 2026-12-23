package io.github.lorgioo.tiza;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.os.Environment;
import android.provider.MediaStore;
import android.util.Base64;
import android.view.View;
import android.view.inputmethod.InputMethodManager;
import android.webkit.JavascriptInterface;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Toast;
import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.util.Locale;

/** La misma pizarra que en la web, dentro de la app y sin necesitar conexión. */
public final class Principal extends Activity {
    /** Dominio reservado por Android para los archivos de la propia app: nunca sale a la red. */
    private static final String CASA = "appassets.androidplatform.net";
    private static final int ELIGE = 1;
    private WebView vista;
    private ValueCallback<Uri[]> espera;

    @Override
    protected void onCreate(Bundle b) {
        super.onCreate(b);
        monta();
    }

    private void monta() {
        vista = new WebView(this);
        vista.setBackgroundColor(0xFF191919);
        vista.setOverScrollMode(View.OVER_SCROLL_NEVER);
        WebSettings s = vista.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        s.setSupportZoom(false);
        s.setTextZoom(100);
        vista.addJavascriptInterface(new Puente(), "TizaMovil");
        vista.setWebViewClient(new Cliente());
        vista.setWebChromeClient(new Selector());
        setContentView(vista);
        vista.requestFocus();
        vista.loadUrl("https://" + CASA + "/index.html");
    }

    @Override
    public void onBackPressed() {
        moveTaskToBack(true);
    }

    @Override
    protected void onDestroy() {
        vista.destroy();
        super.onDestroy();
    }

    @Override
    protected void onActivityResult(int que, int como, Intent d) {
        super.onActivityResult(que, como, d);
        if (que != ELIGE || espera == null) return;
        Uri[] v = null;
        if (como == RESULT_OK && d != null) {
            ClipData c = d.getClipData();
            if (c != null) {
                v = new Uri[c.getItemCount()];
                for (int i = 0; i < v.length; i++) v[i] = c.getItemAt(i).getUri();
            } else if (d.getData() != null) {
                v = new Uri[] {d.getData()};
            }
        }
        espera.onReceiveValue(v);
        espera = null;
    }

    private final class Cliente extends WebViewClient {
        /** Todo lo que se carga sale de la app; lo que no esté, no existe. */
        @Override
        public WebResourceResponse shouldInterceptRequest(WebView w, WebResourceRequest r) {
            Uri u = r.getUrl();
            if (!CASA.equals(u.getHost())) return null;
            String p = u.getPath();
            p = p == null || p.equals("/") ? "index.html" : p.substring(1);
            try {
                return new WebResourceResponse(tipo(p), p.endsWith(".wasm") || p.endsWith(".png") ? null : "utf-8", getAssets().open("web/" + p));
            } catch (IOException e) {
                return new WebResourceResponse("text/plain", "utf-8", 404, "No", null, new ByteArrayInputStream(new byte[0]));
            }
        }

        /** Los enlaces se abren en el navegador: aquí dentro sólo está la pizarra. */
        @Override
        public boolean shouldOverrideUrlLoading(WebView w, WebResourceRequest r) {
            if (CASA.equals(r.getUrl().getHost())) return false;
            fuera(r.getUrl());
            return true;
        }

        /** Sin memoria: se empieza de nuevo, con el trabajo que ya estaba guardado. */
        @Override
        public boolean onRenderProcessGone(WebView w, RenderProcessGoneDetail d) {
            w.destroy();
            monta();
            return true;
        }
    }

    private final class Selector extends WebChromeClient {
        @Override
        public boolean onShowFileChooser(WebView w, ValueCallback<Uri[]> c, FileChooserParams p) {
            if (espera != null) espera.onReceiveValue(null);
            espera = c;
            // Muchos archivos de datos no tienen un tipo que Android conozca: se enseñan todos.
            Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*");
            i.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, p.getMode() == FileChooserParams.MODE_OPEN_MULTIPLE);
            try {
                startActivityForResult(i, ELIGE);
                return true;
            } catch (ActivityNotFoundException e) {
                espera = null;
                return false;
            }
        }
    }

    /** Lo que la página puede pedir a la app. */
    private final class Puente {
        /** Android no siempre saca el teclado cuando es la página la que elige dónde se escribe. */
        @JavascriptInterface
        public void teclado() {
            runOnUiThread(() -> {
                vista.requestFocus();
                getSystemService(InputMethodManager.class).showSoftInput(vista, 0);
            });
        }

        /** Guarda en Descargas. */
        @JavascriptInterface
        public boolean guarda(String nombre, String datos) {
            ContentResolver r = getContentResolver();
            ContentValues v = new ContentValues();
            v.put(MediaStore.Downloads.DISPLAY_NAME, nombre);
            v.put(MediaStore.Downloads.MIME_TYPE, tipo(nombre));
            v.put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS + "/Tiza");
            Uri u = null;
            try {
                u = r.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, v);
                if (u == null) return false;
                try (OutputStream o = r.openOutputStream(u)) {
                    if (o == null) return false;
                    o.write(Base64.decode(datos, Base64.DEFAULT));
                }
            } catch (IOException | RuntimeException e) {
                if (u != null) r.delete(u, null, null);
                return false;
            }
            boolean es = Locale.getDefault().getLanguage().equals("es");
            runOnUiThread(() -> Toast.makeText(Principal.this, es ? "Guardado en Descargas/Tiza" : "Saved in Downloads/Tiza", Toast.LENGTH_SHORT).show());
            return true;
        }

        @JavascriptInterface
        public void abre(String enlace) {
            fuera(Uri.parse(enlace));
        }
    }

    private void fuera(Uri u) {
        if (!"https".equals(u.getScheme())) return;
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, u).addCategory(Intent.CATEGORY_BROWSABLE));
        } catch (ActivityNotFoundException e) {
            // Sin navegador no hay dónde abrirlo.
        }
    }

    private static String tipo(String n) {
        String e = n.substring(n.lastIndexOf('.') + 1).toLowerCase(Locale.ROOT);
        switch (e) {
            case "html": return "text/html";
            case "css": return "text/css";
            case "js": return "text/javascript";
            case "wasm": return "application/wasm";
            case "webmanifest": return "application/manifest+json";
            case "png": return "image/png";
            case "svg": return "image/svg+xml";
            case "pdf": return "application/pdf";
            case "csv": return "text/csv";
            default: return "application/octet-stream";
        }
    }
}
