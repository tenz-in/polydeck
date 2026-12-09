package com.polydeck.plus

import android.app.Activity
import android.app.AlertDialog
import android.graphics.Color
import android.graphics.Typeface
import android.net.Uri
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.content.Context
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Button
import android.widget.EditText
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import androidx.webkit.ProfileStore
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import org.json.JSONArray
import org.json.JSONObject
import java.util.UUID

class MainActivity : Activity() {
    private val columns = mutableListOf<BrowserColumn>()
    private val profiles = mutableListOf(BrowserProfile(DEFAULT_PROFILE, "Default"))
    private lateinit var columnContainer: LinearLayout
    private lateinit var horizontalScroll: HorizontalScrollView
    private lateinit var status: TextView
    private var profileStore: ProfileStore? = null
    private var multiProfileAvailable = false
    private var activeColumnIndex = 0

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        multiProfileAvailable = WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)
        loadProfiles()
        buildLayout()
        configureProfiles()
        restoreColumns(savedInstanceState)
    }

    @Suppress("DEPRECATION")
    override fun onBackPressed() {
        val webView = columns.getOrNull(activeColumnIndex)?.webView
        if (webView?.canGoBack() == true) webView.goBack() else super.onBackPressed()
    }

    override fun onResume() {
        super.onResume()
        columns.forEach { it.webView?.onResume() }
    }

    override fun onPause() {
        columns.forEach { it.webView?.onPause() }
        super.onPause()
    }

    override fun onStop() {
        saveWorkspace()
        super.onStop()
    }

    override fun onSaveInstanceState(outState: Bundle) {
        val webViewStates = Bundle()
        columns.forEachIndexed { index, column ->
            column.webView?.let { webView ->
                val state = Bundle()
                webView.saveState(state)
                webViewStates.putBundle(index.toString(), state)
            }
        }
        outState.putBundle(STATE_WEBVIEWS, webViewStates)
        outState.putInt(STATE_ACTIVE_COLUMN, activeColumnIndex)
        saveWorkspace()
        super.onSaveInstanceState(outState)
    }

    override fun onDestroy() {
        columns.forEach { destroyWebView(it.webView) }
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
            setPadding(dp(6), dp(5), dp(6), dp(5))
            setBackgroundColor(Color.rgb(28, 43, 61))
        }
        val title = TextView(this).apply {
            text = "Polydeck+"
            textSize = 18f
            setTypeface(null, Typeface.BOLD)
            setTextColor(Color.WHITE)
        }
        toolbar.addView(title, LinearLayout.LayoutParams(0, dp(44), 1f))
        toolbar.addView(Button(this).apply {
            text = "‹"
            contentDescription = "Previous column"
            setOnClickListener { selectColumn(activeColumnIndex - 1) }
        }, LinearLayout.LayoutParams(dp(48), dp(44)))
        toolbar.addView(Button(this).apply {
            text = "›"
            contentDescription = "Next column"
            setOnClickListener { selectColumn(activeColumnIndex + 1) }
        }, LinearLayout.LayoutParams(dp(48), dp(44)))
        toolbar.addView(Button(this).apply {
            text = "+ Profile"
            isEnabled = multiProfileAvailable
            setOnClickListener { promptCreateProfile() }
        })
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
            isSmoothScrollingEnabled = true
        }
        columnContainer = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        horizontalScroll.addView(columnContainer, ViewGroup.LayoutParams(-2, -1))
        root.addView(horizontalScroll, LinearLayout.LayoutParams(-1, 0, 1f))
        setContentView(root)
    }

    private fun configureProfiles() {
        if (multiProfileAvailable) {
            profileStore = ProfileStore.getInstance()
            profiles.forEach { profileStore?.getOrCreateProfile(it.id) }
            status.text = "Persistent isolated profiles available · ${profiles.size} saved"
        } else {
            status.text = "This WebView provider lacks MULTI_PROFILE. Named-profile columns stay paused; no isolation is simulated."
        }
    }

    private fun loadProfiles() {
        val saved = getPreferences().getString(KEY_PROFILES, null)
        val records = runCatching { JSONArray(saved ?: "[]") }.getOrDefault(JSONArray())
        for (index in 0 until records.length()) {
            val record = records.optJSONObject(index) ?: continue
            val id = record.optString("id")
            val name = record.optString("name").trim()
            if (id.startsWith(PROFILE_PREFIX) && name.isNotBlank() && profiles.none { it.id == id }) {
                profiles.add(BrowserProfile(id, name))
            }
        }
    }

    private fun saveProfiles() {
        val records = JSONArray()
        profiles.forEach { records.put(JSONObject().put("id", it.id).put("name", it.name)) }
        getPreferences().edit().putString(KEY_PROFILES, records.toString()).apply()
        if (multiProfileAvailable) status.text = "Persistent isolated profiles available · ${profiles.size} saved"
    }

    private fun promptCreateProfile() {
        if (!multiProfileAvailable) {
            showMessage("This Android WebView provider does not support isolated browser profiles.")
            return
        }
        val input = EditText(this).apply {
            hint = "Profile name"
            setSingleLine(true)
            setPadding(dp(20), dp(12), dp(20), dp(12))
        }
        AlertDialog.Builder(this)
            .setTitle("Create browser profile")
            .setView(input)
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Create") { _, _ ->
                val name = input.text.toString().trim()
                when {
                    name.isBlank() -> showMessage("Enter a profile name.")
                    name.length > MAX_PROFILE_NAME_LENGTH -> showMessage("Profile names can be at most $MAX_PROFILE_NAME_LENGTH characters.")
                    profiles.any { it.name.equals(name, ignoreCase = true) } -> showMessage("A profile with that name already exists.")
                    else -> {
                        val profile = BrowserProfile("$PROFILE_PREFIX${UUID.randomUUID()}", name)
                        profileStore?.getOrCreateProfile(profile.id)
                        profiles.add(profile)
                        saveProfiles()
                        showMessage("Profile ‘$name’ created.")
                    }
                }
            }
            .show()
    }

    private fun chooseProfile(column: BrowserColumn) {
        if (!multiProfileAvailable) {
            showMessage("MULTI_PROFILE is unavailable. Named profile data is not loaded into the Default profile.")
            return
        }
        val choices = profiles.map { it.name }.toTypedArray()
        AlertDialog.Builder(this)
            .setTitle("Profile for Column ${columns.indexOf(column) + 1}")
            .setSingleChoiceItems(choices, profiles.indexOfFirst { it.id == column.profileId }) { dialog, which ->
                val selected = profiles[which]
                dialog.dismiss()
                if (selected.id != column.profileId) changeColumnProfile(column, selected)
            }
            .setNegativeButton("Cancel", null)
            .show()
    }

    private fun changeColumnProfile(column: BrowserColumn, profile: BrowserProfile) {
        val index = columns.indexOf(column)
        if (index < 0 || !multiProfileAvailable) return
        val currentUrl = column.webView?.url?.takeUnless { it == "about:blank" } ?: column.urlField.text.toString()
        val replacement = createWebView(column, profile.id)
        destroyWebView(column.webView)
        column.webView = replacement
        column.profileId = profile.id
        column.profileButton.text = profile.name
        replaceColumnContent(column, replacement)
        column.urlField.setText(currentUrl)
        replacement?.let { webView ->
            currentUrl.takeIf { it.isNotBlank() }?.let { normalizeUrl(it)?.let(webView::loadUrl) }
                ?: webView.loadUrl("about:blank")
        }
        activeColumnIndex = index
        saveWorkspace()
        horizontalScroll.post { horizontalScroll.smoothScrollTo(column.card.left, 0) }
    }

    private fun restoreColumns(savedInstanceState: Bundle?) {
        val persisted = getPreferences().getString(KEY_COLUMNS, null)
        val records = runCatching { JSONArray(persisted ?: "[]") }.getOrDefault(JSONArray())
        val viewStates = savedInstanceState?.getBundle(STATE_WEBVIEWS)
        for (index in 0 until records.length()) {
            val record = records.optJSONObject(index) ?: continue
            val profileId = record.optString("profile", DEFAULT_PROFILE)
            addColumn(
                url = record.optString("url"),
                widthDp = record.optInt("width", DEFAULT_WIDTH_DP),
                profileId = profileId,
                restoreState = viewStates?.getBundle(index.toString()),
                scrollTo = false,
            )
        }
        if (columns.isEmpty()) addColumn(scrollTo = false)
        activeColumnIndex = (savedInstanceState?.getInt(STATE_ACTIVE_COLUMN, 0) ?: 0).coerceIn(0, columns.lastIndex)
        horizontalScroll.post { selectColumn(activeColumnIndex, smooth = false) }
    }

    private fun addColumn(
        url: String = "",
        widthDp: Int = DEFAULT_WIDTH_DP,
        profileId: String = DEFAULT_PROFILE,
        restoreState: Bundle? = null,
        scrollTo: Boolean = true,
    ) {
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
            setOnClickListener { activateColumn(card) }
        }
        header.addView(label, LinearLayout.LayoutParams(0, dp(42), 1f))
        val profileButton = Button(this).apply {
            text = profileDisplayName(profileId)
            isEnabled = multiProfileAvailable
            setOnClickListener { columns.firstOrNull { it.card === card }?.let(::chooseProfile) }
        }
        header.addView(profileButton, LinearLayout.LayoutParams(-2, dp(42)))
        header.addView(Button(this).apply {
            text = "−"
            contentDescription = "Decrease column width"
            setOnClickListener { resizeColumn(card, widthDp - WIDTH_STEP_DP) }
        }, LinearLayout.LayoutParams(dp(44), dp(42)))
        header.addView(Button(this).apply {
            text = "+"
            contentDescription = "Increase column width"
            setOnClickListener { resizeColumn(card, widthDp + WIDTH_STEP_DP) }
        }, LinearLayout.LayoutParams(dp(44), dp(42)))
        header.addView(Button(this).apply {
            text = "↻"
            contentDescription = "Reload this column"
            setOnClickListener { columns.firstOrNull { it.card === card }?.let(::reloadColumn) }
        }, LinearLayout.LayoutParams(dp(44), dp(42)))
        card.addView(header, LinearLayout.LayoutParams(-1, -2))

        val urlField = EditText(this).apply {
            hint = "https://example.com"
            setSingleLine(true)
            imeOptions = EditorInfo.IME_ACTION_GO
            textSize = 14f
            setOnFocusChangeListener { _, hasFocus -> if (hasFocus) activateColumn(card) }
        }
        val navigate = {
            val column = columns.firstOrNull { it.card === card }
            if (column != null) navigate(column)
        }
        urlField.setOnEditorActionListener { _, action, _ ->
            if (action == EditorInfo.IME_ACTION_GO || action == EditorInfo.IME_ACTION_DONE) { navigate(); true } else false
        }
        val addressRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            addView(urlField, LinearLayout.LayoutParams(0, dp(50), 1f))
            addView(Button(this@MainActivity).apply {
                text = "Go"
                setOnClickListener { navigate() }
            })
        }
        card.addView(addressRow, LinearLayout.LayoutParams(-1, -2))

        val column = BrowserColumn(card, null, urlField, profileButton, widthDp.coerceIn(MIN_WIDTH_DP, MAX_WIDTH_DP), profileId)
        columns.add(column)
        columnContainer.addView(card, LinearLayout.LayoutParams(dp(column.widthDp), -1))
        column.webView = createWebView(column, profileId)
        replaceColumnContent(column, column.webView)
        urlField.setText(url)
        val restored = column.webView?.let { webView -> restoreState?.let(webView::restoreState) }
        if (restored == null) {
            column.webView?.let { webView ->
                if (url.isNotBlank()) normalizeUrl(url)?.let(webView::loadUrl) else webView.loadUrl("about:blank")
            }
        }
        if (scrollTo) selectColumn(columns.lastIndex)
        saveWorkspace()
    }

    private fun createWebView(column: BrowserColumn, profileId: String): WebView? {
        if (!multiProfileAvailable && profileId != DEFAULT_PROFILE) return null
        return WebView(this).apply {
            if (multiProfileAvailable) WebViewCompat.setProfile(this, profileId)
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean =
                    request.url.scheme !in setOf("http", "https", "about")

                override fun onPageStarted(view: WebView, url: String?, favicon: android.graphics.Bitmap?) {
                    super.onPageStarted(view, url, favicon)
                    if (column.webView !== view) return
                    if (!column.urlField.hasFocus()) column.urlField.setText(url.orEmpty().takeUnless { it == "about:blank" }.orEmpty())
                    saveWorkspace()
                }
            }
            setOnTouchListener { _, _ -> activateColumn(column.card); false }
            setOnFocusChangeListener { _, hasFocus -> if (hasFocus) activateColumn(column.card) }
        }
    }

    private fun replaceColumnContent(column: BrowserColumn, webView: WebView?) {
        (column.contentView?.parent as? ViewGroup)?.removeView(column.contentView)
        val content: View = if (webView != null) {
            webView
        } else {
            TextView(this).apply {
                text = "This column uses ‘${profileDisplayName(column.profileId)}’. The installed WebView provider does not support MULTI_PROFILE, so the page is paused to protect profile isolation."
                textSize = 16f
                gravity = Gravity.CENTER
                setPadding(dp(24), dp(24), dp(24), dp(24))
            }
        }
        column.contentView = content
        column.card.addView(content, LinearLayout.LayoutParams(-1, 0, 1f))
    }

    private fun navigate(column: BrowserColumn) {
        if (!multiProfileAvailable && column.profileId != DEFAULT_PROFILE) {
            showMessage("This WebView provider lacks MULTI_PROFILE. The named-profile page remains paused.")
            return
        }
        val destination = normalizeUrl(column.urlField.text.toString())
        if (destination == null) {
            column.urlField.error = "Enter an http or https address"
            return
        }
        val webView = column.webView ?: return
        activeColumnIndex = columns.indexOf(column).coerceAtLeast(0)
        column.urlField.clearFocus()
        (getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager).hideSoftInputFromWindow(column.urlField.windowToken, 0)
        webView.loadUrl(destination)
        horizontalScroll.smoothScrollTo(column.card.left, 0)
    }

    private fun reloadColumn(column: BrowserColumn) {
        column.webView?.reload()
        activeColumnIndex = columns.indexOf(column).coerceAtLeast(0)
    }

    private fun selectColumn(index: Int, smooth: Boolean = true) {
        if (columns.isEmpty()) return
        activeColumnIndex = index.coerceIn(0, columns.lastIndex)
        val target = columns[activeColumnIndex]
        horizontalScroll.post {
            if (columns.getOrNull(activeColumnIndex) !== target) return@post
            if (smooth) horizontalScroll.smoothScrollTo(target.card.left, 0)
            else horizontalScroll.scrollTo(target.card.left, 0)
        }
        target.webView?.requestFocus()
    }

    private fun activateColumn(card: View) {
        val index = columns.indexOfFirst { it.card === card }
        if (index >= 0) activeColumnIndex = index
    }

    private fun resizeColumn(card: View, requestedWidthDp: Int) {
        val column = columns.firstOrNull { it.card === card } ?: return
        column.widthDp = requestedWidthDp.coerceIn(MIN_WIDTH_DP, MAX_WIDTH_DP)
        card.layoutParams = card.layoutParams.apply { width = dp(column.widthDp) }
        card.requestLayout()
        saveWorkspace()
    }

    private fun saveWorkspace() {
        val records = JSONArray()
        columns.forEach { column ->
            val currentUrl = column.webView?.url?.takeUnless { it == "about:blank" }
            val typedUrl = column.urlField.text.toString().trim()
            records.put(JSONObject()
                .put("url", currentUrl ?: typedUrl)
                .put("width", column.widthDp)
                .put("profile", column.profileId))
        }
        getPreferences().edit().putString(KEY_COLUMNS, records.toString()).apply()
    }

    private fun destroyWebView(webView: WebView?) {
        if (webView == null) return
        webView.stopLoading()
        webView.onPause()
        (webView.parent as? ViewGroup)?.removeView(webView)
        webView.removeAllViews()
        webView.destroy()
    }

    private fun normalizeUrl(input: String): String? {
        val raw = input.trim()
        if (raw.isEmpty()) return null
        val candidate = if (raw.contains("://")) raw else "https://$raw"
        val uri = runCatching { Uri.parse(candidate) }.getOrNull() ?: return null
        return candidate.takeIf { uri.scheme in setOf("http", "https") && !uri.host.isNullOrBlank() }
    }

    private fun profileDisplayName(id: String): String = profiles.firstOrNull { it.id == id }?.name ?: "Unknown profile"

    private fun getPreferences() = getSharedPreferences(PREFS, MODE_PRIVATE)

    private fun showMessage(message: String) = Toast.makeText(this, message, Toast.LENGTH_LONG).show()

    private fun dp(value: Int): Int = (value * resources.displayMetrics.density).toInt()

    private data class BrowserProfile(val id: String, val name: String)

    private data class BrowserColumn(
        val card: LinearLayout,
        var webView: WebView?,
        val urlField: EditText,
        val profileButton: Button,
        var widthDp: Int,
        var profileId: String,
        var contentView: View? = null,
    )

    companion object {
        private const val PREFS = "polydeck_android"
        private const val KEY_COLUMNS = "columns"
        private const val KEY_PROFILES = "profiles"
        private const val STATE_WEBVIEWS = "webview_states"
        private const val STATE_ACTIVE_COLUMN = "active_column"
        private const val PROFILE_PREFIX = "polydeck-"
        private const val DEFAULT_PROFILE = "polydeck-default"
        private const val DEFAULT_WIDTH_DP = 390
        private const val WIDTH_STEP_DP = 40
        private const val MIN_WIDTH_DP = 280
        private const val MAX_WIDTH_DP = 640
        private const val MAX_PROFILE_NAME_LENGTH = 32
    }
}
