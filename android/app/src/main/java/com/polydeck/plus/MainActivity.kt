package com.polydeck.plus

import android.app.Activity
import android.graphics.Color
import android.graphics.Typeface
import android.net.Uri
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Button
import android.widget.EditText
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.webkit.ProfileStore
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import org.json.JSONArray
import org.json.JSONObject

class MainActivity : Activity() {
    private val columns = mutableListOf<BrowserColumn>()
    private lateinit var columnContainer: LinearLayout
    private lateinit var horizontalScroll: HorizontalScrollView
    private lateinit var status: TextView
    private var profileStore: ProfileStore? = null
    private var activeWebView: WebView? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        buildLayout()
        configureProfiles()
        restoreColumns()
    }

    @Suppress("DEPRECATION")
    override fun onBackPressed() {
        val webView = activeWebView
        if (webView?.canGoBack() == true) webView.goBack() else super.onBackPressed()
    }

    override fun onResume() {
        super.onResume()
        columns.forEach { it.webView.onResume() }
    }

    override fun onPause() {
        columns.forEach { it.webView.onPause() }
        super.onPause()
    }

    override fun onStop() {
        saveColumns()
        super.onStop()
    }

    override fun onDestroy() {
        columns.forEach { column ->
            (column.webView.parent as? ViewGroup)?.removeView(column.webView)
            column.webView.destroy()
        }
        columns.clear()
        super.onDestroy()
    }

    private fun buildLayout() {
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Color.rgb(245, 247, 250))
        }
        val toolbar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(12), dp(8), dp(12), dp(8))
            setBackgroundColor(Color.rgb(28, 43, 61))
        }
        val title = TextView(this).apply {
            text = "Polydeck+"
            textSize = 20f
            setTypeface(null, Typeface.BOLD)
            setTextColor(Color.WHITE)
        }
        toolbar.addView(title, LinearLayout.LayoutParams(0, dp(44), 1f))
        toolbar.addView(Button(this).apply {
            text = "+ Column"
            setOnClickListener { addColumn() }
        })
        root.addView(toolbar, LinearLayout.LayoutParams(-1, -2))

        status = TextView(this).apply {
            textSize = 12f
            setPadding(dp(12), dp(5), dp(12), dp(5))
            setTextColor(Color.DKGRAY)
        }
        root.addView(status, LinearLayout.LayoutParams(-1, -2))

        horizontalScroll = HorizontalScrollView(this).apply {
            isFillViewport = true
            isHorizontalScrollBarEnabled = true
        }
        columnContainer = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        horizontalScroll.addView(columnContainer, ViewGroup.LayoutParams(-2, -1))
        root.addView(horizontalScroll, LinearLayout.LayoutParams(-1, 0, 1f))
        setContentView(root)
    }

    private fun configureProfiles() {
        if (WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)) {
            profileStore = ProfileStore.getInstance()
            profileStore?.getOrCreateProfile(DEFAULT_PROFILE)
            status.text = "AndroidX persistent browser profiles available · Default profile"
        } else {
            status.text = "This WebView provider does not support isolated profiles; columns use the shared default session."
        }
    }

    private fun restoreColumns() {
        val saved = getSharedPreferences(PREFS, MODE_PRIVATE).getString(KEY_COLUMNS, null)
        val records = runCatching { JSONArray(saved ?: "[]") }.getOrDefault(JSONArray())
        for (index in 0 until records.length()) {
            val record = records.optJSONObject(index) ?: continue
            addColumn(record.optString("url"), record.optInt("width", DEFAULT_WIDTH_DP), scrollTo = false)
        }
        if (columns.isEmpty()) addColumn()
    }

    private fun addColumn(url: String = "", widthDp: Int = DEFAULT_WIDTH_DP, scrollTo: Boolean = true) {
        val webView = WebView(this)
        if (WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)) {
            WebViewCompat.setProfile(webView, DEFAULT_PROFILE)
        }
        webView.settings.javaScriptEnabled = true
        webView.settings.domStorageEnabled = true
        webView.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean =
                request.url.scheme !in setOf("http", "https", "about")

            override fun onPageStarted(view: WebView, url: String?, favicon: android.graphics.Bitmap?) {
                super.onPageStarted(view, url, favicon)
                val column = columns.firstOrNull { it.webView === view } ?: return
                if (!column.urlField.hasFocus()) column.urlField.setText(url.orEmpty().takeUnless { it == "about:blank" }.orEmpty())
                saveColumns()
            }
        }
        webView.setOnTouchListener { _, _ -> activeWebView = webView; false }

        val card = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(5), dp(5), dp(5), dp(5))
            setBackgroundColor(Color.WHITE)
        }
        val header = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        val label = TextView(this).apply {
            text = "Column ${columns.size + 1}"
            textSize = 14f
            setTypeface(null, Typeface.BOLD)
        }
        header.addView(label, LinearLayout.LayoutParams(0, dp(42), 1f))
        header.addView(Button(this).apply {
            text = "−"
            setOnClickListener { resizeColumn(card, widthDp - WIDTH_STEP_DP) }
        }, LinearLayout.LayoutParams(dp(48), dp(42)))
        header.addView(Button(this).apply {
            text = "+"
            setOnClickListener { resizeColumn(card, widthDp + WIDTH_STEP_DP) }
        }, LinearLayout.LayoutParams(dp(48), dp(42)))
        card.addView(header, LinearLayout.LayoutParams(-1, -2))

        val addressRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        val urlField = EditText(this).apply {
            hint = "https://example.com"
            setSingleLine(true)
            imeOptions = EditorInfo.IME_ACTION_GO
            textSize = 14f
        }
        val navigate = {
            val destination = normalizeUrl(urlField.text.toString())
            if (destination != null) {
                activeWebView = webView
                urlField.clearFocus()
                webView.loadUrl(destination)
            } else {
                urlField.error = "Enter an http or https address"
            }
        }
        urlField.setOnEditorActionListener { _, action, _ ->
            if (action == EditorInfo.IME_ACTION_GO || action == EditorInfo.IME_ACTION_DONE) { navigate(); true } else false
        }
        addressRow.addView(urlField, LinearLayout.LayoutParams(0, dp(50), 1f))
        addressRow.addView(Button(this).apply {
            text = "Go"
            setOnClickListener { navigate() }
        })
        card.addView(addressRow, LinearLayout.LayoutParams(-1, -2))
        card.addView(webView, LinearLayout.LayoutParams(-1, 0, 1f))

        val column = BrowserColumn(card, webView, urlField, widthDp.coerceIn(MIN_WIDTH_DP, MAX_WIDTH_DP))
        columns.add(column)
        columnContainer.addView(card, LinearLayout.LayoutParams(dp(column.widthDp), -1))
        webView.setOnFocusChangeListener { _, hasFocus -> if (hasFocus) activeWebView = webView }
        urlField.setText(url)
        if (url.isNotBlank()) normalizeUrl(url)?.let(webView::loadUrl)
        else webView.loadUrl("about:blank")

        saveColumns()
        if (scrollTo) horizontalScroll.post { horizontalScroll.smoothScrollTo(columnContainer.width, 0) }
    }

    private fun resizeColumn(card: View, requestedWidthDp: Int) {
        val column = columns.firstOrNull { it.card === card } ?: return
        column.widthDp = requestedWidthDp.coerceIn(MIN_WIDTH_DP, MAX_WIDTH_DP)
        card.layoutParams = card.layoutParams.apply { width = dp(column.widthDp) }
        card.requestLayout()
        saveColumns()
    }

    private fun saveColumns() {
        val records = JSONArray()
        columns.forEach { column ->
            val url = column.webView.url.orEmpty().takeUnless { it == "about:blank" }.orEmpty()
            records.put(JSONObject().put("url", url).put("width", column.widthDp))
        }
        getSharedPreferences(PREFS, MODE_PRIVATE).edit().putString(KEY_COLUMNS, records.toString()).apply()
    }

    private fun normalizeUrl(input: String): String? {
        val raw = input.trim()
        if (raw.isEmpty()) return null
        val candidate = if (raw.contains("://")) raw else "https://$raw"
        val uri = runCatching { Uri.parse(candidate) }.getOrNull() ?: return null
        return candidate.takeIf { uri.scheme in setOf("http", "https") && !uri.host.isNullOrBlank() }
    }

    private fun dp(value: Int): Int = (value * resources.displayMetrics.density).toInt()

    private data class BrowserColumn(
        val card: View,
        val webView: WebView,
        val urlField: EditText,
        var widthDp: Int,
    )

    companion object {
        private const val PREFS = "polydeck_android"
        private const val KEY_COLUMNS = "columns"
        private const val DEFAULT_PROFILE = "polydeck-default"
        private const val DEFAULT_WIDTH_DP = 390
        private const val WIDTH_STEP_DP = 40
        private const val MIN_WIDTH_DP = 280
        private const val MAX_WIDTH_DP = 640
    }
}
