package com.polydeck.plus

import android.app.Activity
import android.app.AlertDialog
import android.content.Context
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.animation.ValueAnimator
import android.view.Gravity
import android.view.Menu
import android.view.View
import android.view.ViewGroup
import android.view.WindowInsets
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.PopupMenu
import android.widget.SeekBar
import android.widget.TextView
import android.widget.Toast
import androidx.webkit.ProfileStore
import androidx.webkit.WebViewAssetLoader
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import org.json.JSONArray
import org.json.JSONObject
import java.util.UUID

class MainActivity : Activity() {
    private val columns = mutableListOf<BrowserColumn>()
    private val profiles = mutableListOf(BrowserProfile(DEFAULT_PROFILE, "Default"))
    private val workspaces = mutableListOf<Workspace>()
    private lateinit var root: LinearLayout
    private lateinit var topBar: LinearLayout
    private lateinit var phoneColumnBar: LinearLayout
    private lateinit var brandContainer: LinearLayout
    private lateinit var brandWordmark: TextView
    private lateinit var workspaceButton: TextView
    private lateinit var brandMark: TextView
    private lateinit var phoneColumnButton: TextView
    private lateinit var phoneColumnPosition: TextView
    private lateinit var phoneColumnMenuButton: TextView
    private lateinit var horizontalScroll: ColumnScrollView
    private lateinit var columnContainer: LinearLayout
    private lateinit var appMenuButton: TextView
    private var profileStore: ProfileStore? = null
    private val debugAssetLoader by lazy {
        WebViewAssetLoader.Builder()
            .addPathHandler("/assets/", WebViewAssetLoader.AssetsPathHandler(this))
            .build()
    }
    private var multiProfileAvailable = false
    private var activeColumnIndex = 0
    private var activeWorkspaceId = ""
    private var themeChoice = THEME_SYSTEM
    private var palette = Palette.light()
    private var lastWindowWidthDp = -1
    private var phoneNavigationVisible = true
    private var phoneNavigationAnimator: ValueAnimator? = null
    private var scrollDirection = 0
    private var scrollDistancePx = 0
    private var suppressScrollUntil = 0L

    private val currentWorkspace: Workspace
        get() = workspaces.first { it.id == activeWorkspaceId }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.setSoftInputMode(android.view.WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE)
        multiProfileAvailable = WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)
        profileStore = if (multiProfileAvailable) ProfileStore.getInstance() else null
        loadProfiles()
        loadWorkspaces()
        themeChoice = preferences().getString(KEY_THEME, THEME_SYSTEM) ?: THEME_SYSTEM
        buildShell()
        applyTheme()
        restoreActiveWorkspace(savedInstanceState)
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
        saveWorkspace()
        super.onPause()
    }

    override fun onStop() {
        saveWorkspace()
        super.onStop()
    }

    override fun onSaveInstanceState(outState: Bundle) {
        val viewStates = Bundle()
        columns.forEachIndexed { index, column ->
            val state = Bundle()
            column.webView?.saveState(state)
            viewStates.putBundle(index.toString(), state)
        }
        outState.putBundle(STATE_WEBVIEWS, viewStates)
        outState.putInt(STATE_ACTIVE_COLUMN, activeColumnIndex)
        outState.putString(STATE_ACTIVE_WORKSPACE, activeWorkspaceId)
        saveWorkspace()
        super.onSaveInstanceState(outState)
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        applyTheme()
        root.post { updateAdaptiveLayout(scrollToActive = true) }
    }

    override fun onDestroy() {
        columns.forEach { destroyWebView(it.webView) }
        columns.clear()
        super.onDestroy()
    }

    private fun buildShell() {
        root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            clipChildren = true
            clipToPadding = false
            setOnApplyWindowInsetsListener { view, insets ->
                val safe = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                    insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
                } else null
                val left = safe?.left ?: insets.systemWindowInsetLeft
                val top = safe?.top ?: insets.systemWindowInsetTop
                val right = safe?.right ?: insets.systemWindowInsetRight
                val bottom = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                    maxOf(safe?.bottom ?: 0, insets.getInsets(WindowInsets.Type.ime()).bottom)
                } else insets.systemWindowInsetBottom
                view.setPadding(left, top, right, bottom)
                insets
            }
        }

        topBar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(8), 0, dp(4), 0)
        }
        brandContainer = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumWidth = 0
        }
        brandMark = TextView(this).apply {
            text = "P"
            gravity = Gravity.CENTER
            textSize = 14f
            setTypeface(null, Typeface.BOLD)
            setTextColor(Color.WHITE)
            background = rounded(palette.accentStrong, dp(6))
        }
        brandContainer.addView(brandMark, LinearLayout.LayoutParams(dp(24), dp(24)).apply { marginEnd = dp(6) })
        brandWordmark = TextView(this).apply {
            text = "Polydeck+"
            textSize = 15f
            setTypeface(null, Typeface.BOLD)
            setTextColor(palette.text)
        }
        brandContainer.addView(brandWordmark)
        topBar.addView(brandContainer, LinearLayout.LayoutParams(-2, dp(APP_BAR_HEIGHT)))

        workspaceButton = textButton("Personal  ⌄", UiRole.NORMAL).apply {
            gravity = Gravity.CENTER_VERTICAL or Gravity.START
            maxLines = 1
            ellipsize = android.text.TextUtils.TruncateAt.END
            setPadding(dp(4), 0, dp(4), 0)
            setOnClickListener { showWorkspacePicker() }
        }
        topBar.addView(workspaceButton, LinearLayout.LayoutParams(dp(136), dp(APP_BAR_HEIGHT)).apply {
            marginStart = dp(4)
            marginEnd = dp(4)
        })
        topBar.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f))
        appMenuButton = textButton("⋮", UiRole.NORMAL).apply {
            textSize = 22f
            gravity = Gravity.CENTER
            contentDescription = "Application menu"
            setOnClickListener { showAppMenu() }
        }
        topBar.addView(appMenuButton, LinearLayout.LayoutParams(dp(48), dp(APP_BAR_HEIGHT)))
        root.addView(topBar, LinearLayout.LayoutParams(-1, dp(APP_BAR_HEIGHT)))

        phoneColumnBar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(2), 0, dp(2), 0)
        }
        phoneColumnBar.addView(textButton("‹", UiRole.NORMAL).apply {
            textSize = 24f
            contentDescription = "Previous column"
            setOnClickListener { selectColumn(activeColumnIndex - 1) }
        }, LinearLayout.LayoutParams(dp(44), dp(PHONE_COLUMN_BAR_HEIGHT)))
        phoneColumnButton = textButton("Column 1  ⌄", UiRole.NORMAL).apply {
            gravity = Gravity.CENTER
            setOnClickListener { showColumnPicker() }
        }
        phoneColumnBar.addView(phoneColumnButton, LinearLayout.LayoutParams(0, dp(PHONE_COLUMN_BAR_HEIGHT), 1f))
        phoneColumnPosition = TextView(this).apply {
            textSize = 11f
            gravity = Gravity.CENTER
            minWidth = dp(32)
            contentDescription = "Column position"
        }
        phoneColumnBar.addView(phoneColumnPosition, LinearLayout.LayoutParams(dp(36), dp(PHONE_COLUMN_BAR_HEIGHT)))
        phoneColumnBar.addView(textButton("›", UiRole.NORMAL).apply {
            textSize = 24f
            contentDescription = "Next column"
            setOnClickListener { selectColumn(activeColumnIndex + 1) }
        }, LinearLayout.LayoutParams(dp(44), dp(PHONE_COLUMN_BAR_HEIGHT)))
        phoneColumnMenuButton = textButton("⋯", UiRole.NORMAL).apply {
            textSize = 20f
            contentDescription = "Column options"
            setOnClickListener { columns.getOrNull(activeColumnIndex)?.let(::showColumnMenu) }
        }
        phoneColumnBar.addView(phoneColumnMenuButton, LinearLayout.LayoutParams(dp(44), dp(PHONE_COLUMN_BAR_HEIGHT)))
        root.addView(phoneColumnBar, LinearLayout.LayoutParams(-1, dp(PHONE_COLUMN_BAR_HEIGHT)))

        horizontalScroll = ColumnScrollView(this).apply {
            isFillViewport = false
            isHorizontalScrollBarEnabled = true
            isSmoothScrollingEnabled = true
            overScrollMode = View.OVER_SCROLL_NEVER
            setOnTouchListener { _, event ->
                // Keep horizontal page gestures in the site WebView. Tablet column scrolling is
                // available from the column-header strip and accessibility controls.
                if (event.action == android.view.MotionEvent.ACTION_DOWN) {
                    val onColumnHeader = event.y <= dp(COLUMN_HEADER_HEIGHT)
                    if (!onColumnHeader) requestDisallowInterceptTouchEvent(true)
                }
                false
            }
        }
        columnContainer = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.TOP
        }
        horizontalScroll.addView(columnContainer, ViewGroup.LayoutParams(-2, -1))
        root.addView(horizontalScroll, LinearLayout.LayoutParams(-1, 0, 1f))
        setContentView(root)
        root.addOnLayoutChangeListener { _, left, _, right, _, _, _, _, _ ->
            val widthDp = ((right - left - root.paddingLeft - root.paddingRight) / resources.displayMetrics.density).toInt()
            if (widthDp > 0 && widthDp != lastWindowWidthDp) {
                lastWindowWidthDp = widthDp
                updateAdaptiveLayout(scrollToActive = true)
            }
        }
    }

    private fun restoreActiveWorkspace(savedInstanceState: Bundle?) {
        val storedId = savedInstanceState?.getString(STATE_ACTIVE_WORKSPACE)
            ?: preferences().getString(KEY_ACTIVE_WORKSPACE, null)
        activeWorkspaceId = storedId?.takeIf { id -> workspaces.any { it.id == id } } ?: workspaces.first().id
        val current = currentWorkspace
        val initial = current.columns.ifEmpty { mutableListOf(ColumnSpec()) }
        val viewStates = savedInstanceState?.getBundle(STATE_WEBVIEWS)
        initial.forEachIndexed { index, spec -> addColumn(spec, viewStates?.getBundle(index.toString()), scrollTo = false) }
        activeColumnIndex = (savedInstanceState?.getInt(STATE_ACTIVE_COLUMN, current.activeColumn) ?: current.activeColumn).coerceIn(0, columns.lastIndex)
        updateLabels()
        root.post { updateAdaptiveLayout(scrollToActive = true) }
    }

    private fun loadProfiles() {
        val raw = preferences().getString(KEY_PROFILES, null)
        val records = runCatching { JSONArray(raw ?: "[]") }.getOrDefault(JSONArray())
        repeat(records.length()) { index ->
            val record = records.optJSONObject(index) ?: return@repeat
            val id = record.optString("id")
            val name = record.optString("name").trim()
            if (id.startsWith(PROFILE_PREFIX) && name.isNotBlank() && profiles.none { it.id == id }) {
                profiles.add(BrowserProfile(id, name))
            }
        }
    }

    private fun loadWorkspaces() {
        val raw = preferences().getString(KEY_WORKSPACES, null)
        if (raw != null) {
            val stored = runCatching { JSONObject(raw) }.getOrNull()
            val list = stored?.optJSONArray("items") ?: JSONArray()
            repeat(list.length()) { index ->
                val entry = list.optJSONObject(index) ?: return@repeat
                val id = entry.optString("id")
                val name = entry.optString("name").trim()
                if (id.isBlank() || name.isBlank()) return@repeat
                val specs = mutableListOf<ColumnSpec>()
                val savedColumns = entry.optJSONArray("columns") ?: JSONArray()
                repeat(savedColumns.length()) { columnIndex ->
                    val record = savedColumns.optJSONObject(columnIndex) ?: return@repeat
                    specs.add(ColumnSpec(
                        url = record.optString("url"),
                        widthDp = record.optInt("width", DEFAULT_WIDTH_DP).coerceIn(MIN_WIDTH_DP, MAX_WIDTH_DP),
                        profileId = record.optString("profile", DEFAULT_PROFILE).ifBlank { DEFAULT_PROFILE },
                        title = record.optString("title"),
                    ))
                }
                workspaces.add(Workspace(id, name, specs, entry.optInt("active", 0)))
            }
        }

        if (workspaces.isEmpty()) {
            val legacy = runCatching { JSONArray(preferences().getString(KEY_COLUMNS, "[]")) }.getOrDefault(JSONArray())
            val specs = mutableListOf<ColumnSpec>()
            repeat(legacy.length()) { index ->
                val row = legacy.optJSONObject(index) ?: return@repeat
                specs.add(ColumnSpec(row.optString("url"), row.optInt("width", DEFAULT_WIDTH_DP), row.optString("profile", DEFAULT_PROFILE)))
            }
            workspaces.add(Workspace(DEFAULT_WORKSPACE_ID, "Personal", specs.ifEmpty { mutableListOf(ColumnSpec()) }))
            saveWorkspaces()
        }
    }

    private fun saveWorkspace() {
        if (workspaces.isEmpty() || activeWorkspaceId.isBlank()) return
        currentWorkspace.columns.clear()
        columns.forEach { column ->
            val currentUrl = column.webView?.url?.takeUnless { it == "about:blank" }.orEmpty().ifBlank { column.url }
            currentWorkspace.columns.add(ColumnSpec(currentUrl, column.preferredWidthDp, column.profileId, column.customTitle))
        }
        currentWorkspace.activeColumn = activeColumnIndex
        saveWorkspaces()
    }

    private fun saveWorkspaces() {
        val entries = JSONArray()
        workspaces.forEach { workspace ->
            val savedColumns = JSONArray()
            workspace.columns.forEach { column ->
                savedColumns.put(JSONObject()
                    .put("url", column.url)
                    .put("width", column.widthDp)
                    .put("profile", column.profileId)
                    .put("title", column.title))
            }
            entries.put(JSONObject()
                .put("id", workspace.id)
                .put("name", workspace.name)
                .put("active", workspace.activeColumn)
                .put("columns", savedColumns))
        }
        preferences().edit()
            .putString(KEY_WORKSPACES, JSONObject()
                .put("active", activeWorkspaceId)
                .put("items", entries).toString())
            .putString(KEY_ACTIVE_WORKSPACE, activeWorkspaceId)
            .apply()
    }

    private fun addColumn(spec: ColumnSpec = ColumnSpec(), restoreState: Bundle? = null, scrollTo: Boolean = true) {
        if (columns.size >= MAX_COLUMNS) {
            showMessage("A workspace can have up to $MAX_COLUMNS columns.")
            return
        }
        val card = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            clipChildren = true
        }
        val header = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(8), dp(2), dp(4), dp(2))
        }
        val label = TextView(this).apply {
            textSize = 12f
            setTypeface(null, Typeface.BOLD)
            gravity = Gravity.CENTER_VERTICAL
            maxLines = 1
            ellipsize = android.text.TextUtils.TruncateAt.END
        }
        header.addView(label, LinearLayout.LayoutParams(0, dp(COLUMN_HEADER_HEIGHT), 1f))
        val profileBadge = TextView(this).apply {
            textSize = 10f
            gravity = Gravity.CENTER
            setTypeface(null, Typeface.BOLD)
            minimumWidth = dp(24)
            minHeight = dp(24)
            contentDescription = "Browser profile"
        }
        profileBadge.visibility = View.GONE
        val menuButton = textButton("⋯", UiRole.NORMAL).apply {
            textSize = 20f
            contentDescription = "Column options"
        }
        header.addView(menuButton, LinearLayout.LayoutParams(dp(44), dp(COLUMN_HEADER_HEIGHT)))
        card.addView(header, LinearLayout.LayoutParams(-1, dp(COLUMN_HEADER_HEIGHT)))

        val frame = FrameLayout(this)
        card.addView(frame, LinearLayout.LayoutParams(-1, 0, 1f))
        val width = spec.widthDp.coerceIn(MIN_WIDTH_DP, MAX_WIDTH_DP)
        val column = BrowserColumn(card, header, label, profileBadge, menuButton, frame, width, spec.profileId, spec.title, spec.url)
        columns.add(column)
        menuButton.setOnClickListener { showColumnMenu(column) }
        label.setOnClickListener { activateColumn(column) }
        profileBadge.setOnClickListener { chooseProfile(column) }
        val webView = createWebView(column)
        column.webView = webView
        if (webView != null) {
            frame.addView(webView, FrameLayout.LayoutParams(-1, -1))
            val restored = restoreState?.let(webView::restoreState)
            if (restored == null && spec.url.isNotBlank()) normalizeUrl(spec.url)?.let(webView::loadUrl)
        } else {
            frame.addView(profileUnavailableView(column), FrameLayout.LayoutParams(-1, -1))
        }
        columnContainer.addView(card, LinearLayout.LayoutParams(dp(renderedWidthDp(column)), -1))
        updateColumnHeader(column)
        if (scrollTo) selectColumn(columns.lastIndex)
    }

    private fun createWebView(column: BrowserColumn): WebView? {
        if (!multiProfileAvailable && column.profileId != DEFAULT_PROFILE) return null
        if (multiProfileAvailable) profileStore?.getOrCreateProfile(column.profileId)
        return WebView(this).apply {
            if (multiProfileAvailable) WebViewCompat.setProfile(this, column.profileId)
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean =
                    request.url.scheme !in setOf("http", "https", "about")

                override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? {
                    val isDebuggable = (applicationInfo.flags and android.content.pm.ApplicationInfo.FLAG_DEBUGGABLE) != 0
                    if (isDebuggable && request.url.host == DEBUG_ASSET_HOST) {
                        return debugAssetLoader.shouldInterceptRequest(request.url)
                    }
                    return super.shouldInterceptRequest(view, request)
                }

                override fun onPageStarted(view: WebView, url: String?, favicon: android.graphics.Bitmap?) {
                    super.onPageStarted(view, url, favicon)
                    url?.takeUnless { it == "about:blank" }?.let { column.url = it }
                    if (column.webView === view) saveWorkspace()
                }
            }
            setBackgroundColor(palette.surface)
            setOnTouchListener { _, event ->
                if (event.action == android.view.MotionEvent.ACTION_DOWN) activateColumn(column)
                false
            }
            setOnScrollChangeListener { _, _, scrollY, _, _ -> handleWebViewScroll(column, scrollY) }
        }
    }

    private fun profileUnavailableView(column: BrowserColumn): TextView = TextView(this).apply {
        text = "${profileName(column.profileId)} profile is paused because this WebView provider does not support isolated browser profiles. No page data is loaded into another profile."
        textSize = 14f
        gravity = Gravity.CENTER
        setTextColor(palette.muted)
        setPadding(dp(24), dp(24), dp(24), dp(24))
        setBackgroundColor(palette.surface)
    }

    private fun showAppMenu() {
        revealNavigationForInteraction()
        val popup = newPopup(appMenuButton)
        popup.menu.add(Menu.NONE, MENU_ADD_COLUMN, 0, "Add column")
        popup.menu.add(Menu.NONE, MENU_NEW_WORKSPACE, 1, "New workspace")
        popup.menu.add(Menu.NONE, MENU_RENAME_WORKSPACE, 2, "Rename workspace")
        popup.menu.add(Menu.NONE, MENU_DELETE_WORKSPACE, 3, "Delete workspace…").isEnabled = workspaces.size > 1
        popup.menu.add(Menu.NONE, MENU_NEW_PROFILE, 4, "Create browser profile")
        val themes = popup.menu.addSubMenu("Theme")
        themes.add(Menu.NONE, MENU_THEME_SYSTEM, 0, themeTitle(THEME_SYSTEM))
        themes.add(Menu.NONE, MENU_THEME_LIGHT, 1, themeTitle(THEME_LIGHT))
        themes.add(Menu.NONE, MENU_THEME_DARK, 2, themeTitle(THEME_DARK))
        popup.setOnMenuItemClickListener { item ->
            when (item.itemId) {
                MENU_ADD_COLUMN -> addColumn()
                MENU_NEW_WORKSPACE -> promptNewWorkspace()
                MENU_RENAME_WORKSPACE -> promptRenameWorkspace()
                MENU_DELETE_WORKSPACE -> confirmDeleteWorkspace()
                MENU_NEW_PROFILE -> promptCreateProfile()
                MENU_THEME_SYSTEM -> setThemeChoice(THEME_SYSTEM)
                MENU_THEME_LIGHT -> setThemeChoice(THEME_LIGHT)
                MENU_THEME_DARK -> setThemeChoice(THEME_DARK)
            }
            true
        }
        popup.show()
    }

    private fun showWorkspacePicker() {
        val popup = newPopup(workspaceButton)
        workspaces.forEachIndexed { index, workspace ->
            val item = popup.menu.add(Menu.NONE, WORKSPACE_MENU_BASE + index, index, workspace.name)
            item.isCheckable = true
            item.isChecked = workspace.id == activeWorkspaceId
        }
        popup.menu.add(Menu.NONE, MENU_NEW_WORKSPACE, workspaces.size + 1, "New workspace…")
        popup.setOnMenuItemClickListener { item ->
            if (item.itemId == MENU_NEW_WORKSPACE) {
                promptNewWorkspace()
            } else {
                val index = item.itemId - WORKSPACE_MENU_BASE
                workspaces.getOrNull(index)?.let { switchWorkspace(it.id) }
            }
            true
        }
        popup.show()
    }

    private fun showColumnMenu(column: BrowserColumn) {
        revealNavigationForInteraction()
        val popup = newPopup(column.menuButton)
        val index = columns.indexOf(column)
        popup.menu.add(Menu.NONE, MENU_EDIT_COLUMN, 0, "Edit column…")
        popup.menu.add(Menu.NONE, MENU_DUPLICATE_COLUMN, 1, "Duplicate column").isEnabled = columns.size < MAX_COLUMNS
        popup.menu.add(Menu.NONE, MENU_MOVE_COLUMN_LEFT, 2, "Move left").isEnabled = index > 0
        popup.menu.add(Menu.NONE, MENU_MOVE_COLUMN_RIGHT, 3, "Move right").isEnabled = index in 0 until columns.lastIndex
        popup.menu.add(Menu.NONE, MENU_OPEN_URL, 4, "Open website…")
        popup.menu.add(Menu.NONE, MENU_BACK, 5, "Back").isEnabled = column.webView?.canGoBack() == true
        popup.menu.add(Menu.NONE, MENU_FORWARD, 6, "Forward").isEnabled = column.webView?.canGoForward() == true
        popup.menu.add(Menu.NONE, MENU_RELOAD, 7, "Reload")
        popup.menu.add(Menu.NONE, MENU_PROFILE, 8, "Profile: ${profileName(column.profileId)}")
        if (isTabletWidth()) popup.menu.add(Menu.NONE, MENU_COLUMN_WIDTH, 9, "Column width…")
        popup.menu.add(Menu.NONE, MENU_CLOSE_COLUMN, 10, "Remove column").isEnabled = columns.size > 1
        popup.setOnMenuItemClickListener { item ->
            when (item.itemId) {
                MENU_EDIT_COLUMN -> promptEditColumn(column)
                MENU_DUPLICATE_COLUMN -> duplicateColumn(column)
                MENU_MOVE_COLUMN_LEFT -> moveColumn(column, -1)
                MENU_MOVE_COLUMN_RIGHT -> moveColumn(column, 1)
                MENU_OPEN_URL -> promptNavigate(column)
                MENU_BACK -> if (column.webView?.canGoBack() == true) column.webView?.goBack()
                MENU_FORWARD -> if (column.webView?.canGoForward() == true) column.webView?.goForward()
                MENU_RELOAD -> column.webView?.reload()
                MENU_PROFILE -> chooseProfile(column)
                MENU_COLUMN_WIDTH -> promptColumnWidth(column)
                MENU_CLOSE_COLUMN -> closeColumn(column)
            }
            true
        }
        popup.show()
    }

    private fun promptEditColumn(column: BrowserColumn) {
        if (columns.none { it === column }) return
        val content = LinearLayout(themeContext()).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(8), dp(20), dp(4))
        }
        val titleField = EditText(themeContext()).apply {
            hint = "Column title (optional)"
            setSingleLine(true)
            setText(column.customTitle)
            setSelection(text.length)
        }
        val urlField = EditText(themeContext()).apply {
            hint = "https://example.com"
            setSingleLine(true)
            inputType = android.text.InputType.TYPE_CLASS_TEXT or android.text.InputType.TYPE_TEXT_VARIATION_URI
            setText(column.webView?.url?.takeUnless { it == "about:blank" } ?: column.url)
            imeOptions = EditorInfo.IME_ACTION_DONE
        }
        content.addView(titleField, LinearLayout.LayoutParams(-1, dp(56)))
        content.addView(urlField, LinearLayout.LayoutParams(-1, dp(56)))
        dialogBuilder().setTitle("Edit column").setView(content)
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Save") { _, _ ->
                val rawUrl = urlField.text.toString().trim()
                val destination = if (rawUrl.isBlank()) "" else normalizeUrl(rawUrl)
                if (destination == null) {
                    showMessage("Enter a valid HTTP or HTTPS address.")
                    return@setPositiveButton
                }
                column.customTitle = titleField.text.toString().trim()
                column.url = destination
                updateColumnHeader(column)
                updateLabels()
                if (destination.isBlank()) column.webView?.loadUrl("about:blank")
                else if (column.webView?.url != destination) column.webView?.loadUrl(destination)
                saveWorkspace()
            }
            .show()
    }

    private fun duplicateColumn(source: BrowserColumn) {
        if (columns.size >= MAX_COLUMNS) {
            showMessage("A workspace can have up to $MAX_COLUMNS columns.")
            return
        }
        val index = columns.indexOf(source)
        if (index < 0) return
        val displayTitle = source.customTitle.ifBlank { "Column ${index + 1}" }
        addColumn(ColumnSpec(
            url = source.webView?.url?.takeUnless { it == "about:blank" } ?: source.url,
            widthDp = source.preferredWidthDp,
            profileId = source.profileId,
            title = "$displayTitle copy",
        ))
    }

    private fun moveColumn(column: BrowserColumn, offset: Int) {
        val from = columns.indexOf(column)
        val to = from + offset
        if (from < 0 || to !in columns.indices) return
        val active = columns.getOrNull(activeColumnIndex)
        columns.removeAt(from)
        columns.add(to, column)
        columnContainer.removeView(column.card)
        columnContainer.addView(column.card, to, column.card.layoutParams)
        activeColumnIndex = columns.indexOf(active).coerceAtLeast(0)
        columns.forEachIndexed { index, item -> updateColumnHeader(item, index) }
        updateLabels()
        saveWorkspace()
        updateAdaptiveLayout(scrollToActive = true)
    }

    private fun showColumnPicker() {
        revealNavigationForInteraction()
        val popup = newPopup(phoneColumnButton)
        columns.forEachIndexed { index, column ->
            popup.menu.add(Menu.NONE, COLUMN_MENU_BASE + index, index, "${columnDisplayTitle(column, index)}${profileSuffix(column.profileId)}")
        }
        popup.setOnMenuItemClickListener { item ->
            selectColumn(item.itemId - COLUMN_MENU_BASE)
            true
        }
        popup.show()
    }

    private fun promptNavigate(column: BrowserColumn) {
        val field = EditText(themeContext()).apply {
            hint = "https://example.com"
            setSingleLine(true)
            inputType = android.text.InputType.TYPE_CLASS_TEXT or android.text.InputType.TYPE_TEXT_VARIATION_URI
            setText(column.webView?.url.orEmpty().takeUnless { it == "about:blank" }.orEmpty())
            setSelection(text.length)
            imeOptions = EditorInfo.IME_ACTION_GO
            setPadding(dp(20), dp(12), dp(20), dp(12))
        }
        dialogBuilder().setTitle("Open website").setView(field)
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Go") { _, _ ->
                val destination = normalizeUrl(field.text.toString())
                if (destination == null) showMessage("Enter a valid HTTP or HTTPS address.")
                else {
                    activeColumnIndex = columns.indexOf(column).coerceAtLeast(0)
                    column.webView?.loadUrl(destination)
                }
            }
            .show()
    }

    private fun promptColumnWidth(column: BrowserColumn) {
        if (!isTabletWidth()) return
        val content = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(24), dp(8), dp(24), dp(4))
        }
        val value = TextView(this).apply {
            gravity = Gravity.CENTER
            textSize = 14f
            setTextColor(palette.text)
        }
        val slider = SeekBar(themeContext()).apply {
            max = MAX_WIDTH_DP - MIN_WIDTH_DP
            progress = column.preferredWidthDp - MIN_WIDTH_DP
            progressTintList = android.content.res.ColorStateList.valueOf(palette.accent)
            thumbTintList = android.content.res.ColorStateList.valueOf(palette.accentStrong)
        }
        fun updateValue(width: Int) { value.text = "$width dp" }
        updateValue(column.preferredWidthDp)
        slider.setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
            override fun onProgressChanged(seekBar: SeekBar?, progress: Int, fromUser: Boolean) = updateValue(progress + MIN_WIDTH_DP)
            override fun onStartTrackingTouch(seekBar: SeekBar?) = Unit
            override fun onStopTrackingTouch(seekBar: SeekBar?) = Unit
        })
        content.addView(value, LinearLayout.LayoutParams(-1, dp(32)))
        content.addView(slider, LinearLayout.LayoutParams(-1, dp(52)))
        dialogBuilder().setTitle("Column ${columns.indexOf(column) + 1} width")
            .setView(content)
            .setNegativeButton("Cancel", null)
            .setNeutralButton("Reset") { _, _ ->
                column.preferredWidthDp = DEFAULT_WIDTH_DP
                updateAdaptiveLayout()
            }
            .setPositiveButton("Done") { _, _ ->
                column.preferredWidthDp = slider.progress + MIN_WIDTH_DP
                updateAdaptiveLayout()
            }
            .show()
    }

    private fun chooseProfile(column: BrowserColumn) {
        if (!multiProfileAvailable) {
            showMessage("This WebView provider does not support isolated browser profiles.")
            return
        }
        val choices = profiles.map { it.name }.toTypedArray()
        dialogBuilder().setTitle("Profile for Column ${columns.indexOf(column) + 1}")
            .setSingleChoiceItems(choices, profiles.indexOfFirst { it.id == column.profileId }) { dialog, which ->
                dialog.dismiss()
                changeColumnProfile(column, profiles[which])
            }
            .setNegativeButton("Cancel", null)
            .show()
    }

    private fun changeColumnProfile(column: BrowserColumn, profile: BrowserProfile) {
        if (!multiProfileAvailable || columns.none { it === column }) return
        val oldWebView = column.webView
        val url = oldWebView?.url?.takeUnless { it == "about:blank" }.orEmpty().ifBlank { column.url }
        if (oldWebView != null) destroyWebView(oldWebView)
        column.profileId = profile.id
        val replacement = createWebView(column)
        column.webView = replacement
        column.frame.removeAllViews()
        if (replacement != null) {
            column.frame.addView(replacement, FrameLayout.LayoutParams(-1, -1))
            if (url.isNotBlank()) replacement.loadUrl(url)
        } else {
            column.frame.addView(profileUnavailableView(column), FrameLayout.LayoutParams(-1, -1))
        }
        updateColumnHeader(column)
        saveWorkspace()
    }

    private fun promptCreateProfile() {
        if (!multiProfileAvailable) {
            showMessage("This WebView provider does not support isolated browser profiles.")
            return
        }
        val input = EditText(themeContext()).apply {
            hint = "Profile name"
            setSingleLine(true)
            setPadding(dp(20), dp(12), dp(20), dp(12))
        }
        dialogBuilder().setTitle("Create browser profile").setView(input)
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Create") { _, _ ->
                val name = input.text.toString().trim()
                when {
                    name.isBlank() -> showMessage("Enter a profile name.")
                    name.length > MAX_PROFILE_NAME_LENGTH -> showMessage("Profile names can be at most $MAX_PROFILE_NAME_LENGTH characters.")
                    profiles.any { it.name.equals(name, ignoreCase = true) } -> showMessage("That profile name already exists.")
                    else -> {
                        val profile = BrowserProfile("$PROFILE_PREFIX${UUID.randomUUID()}", name)
                        profileStore?.getOrCreateProfile(profile.id)
                        profiles.add(profile)
                        saveProfiles()
                        updateLabels()
                    }
                }
            }
            .show()
    }

    private fun promptNewWorkspace() {
        val input = EditText(themeContext()).apply { hint = "Workspace name"; setSingleLine(true) }
        dialogBuilder().setTitle("New workspace").setView(input)
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Create") { _, _ ->
                val name = input.text.toString().trim()
                if (name.isBlank()) showMessage("Enter a workspace name.")
                else if (workspaces.any { it.name.equals(name, true) }) showMessage("That workspace name already exists.")
                else {
                    val workspace = Workspace(UUID.randomUUID().toString(), name, mutableListOf(ColumnSpec()))
                    workspaces.add(workspace)
                    switchWorkspace(workspace.id)
                }
            }
            .show()
    }

    private fun promptRenameWorkspace() {
        val input = EditText(themeContext()).apply {
            setText(currentWorkspace.name)
            setSelection(text.length)
            setSingleLine(true)
        }
        dialogBuilder().setTitle("Rename workspace").setView(input)
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Save") { _, _ ->
                val name = input.text.toString().trim()
                if (name.isBlank()) showMessage("Enter a workspace name.")
                else if (workspaces.any { it.id != activeWorkspaceId && it.name.equals(name, true) }) showMessage("That workspace name already exists.")
                else {
                    currentWorkspace.name = name
                    updateLabels()
                    saveWorkspace()
                }
            }
            .show()
    }

    private fun confirmDeleteWorkspace() {
        if (workspaces.size <= 1) {
            showMessage("Keep at least one workspace.")
            return
        }
        val deletedId = activeWorkspaceId
        val deletedName = currentWorkspace.name
        dialogBuilder().setTitle("Delete workspace?")
            .setMessage("Delete ‘$deletedName’ and its saved column layout? Browser profiles and their data will remain.")
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Delete") { _, _ ->
                if (workspaces.size <= 1 || workspaces.none { it.id == deletedId }) return@setPositiveButton
                val deletedIndex = workspaces.indexOfFirst { it.id == deletedId }
                val replacement = workspaces.getOrNull((deletedIndex + 1) % workspaces.size)
                    ?: workspaces.first { it.id != deletedId }
                switchWorkspace(replacement.id)
                workspaces.removeAll { it.id == deletedId }
                saveWorkspaces()
                updateLabels()
            }
            .show()
    }

    private fun switchWorkspace(id: String) {
        if (id == activeWorkspaceId || workspaces.none { it.id == id }) return
        saveWorkspace()
        columns.forEach { destroyWebView(it.webView) }
        columns.clear()
        columnContainer.removeAllViews()
        activeWorkspaceId = id
        activeColumnIndex = currentWorkspace.activeColumn.coerceAtLeast(0)
        currentWorkspace.columns.ifEmpty { mutableListOf(ColumnSpec()) }.forEach { addColumn(it, scrollTo = false) }
        activeColumnIndex = activeColumnIndex.coerceIn(0, columns.lastIndex)
        updateLabels()
        saveWorkspaces()
        root.post { updateAdaptiveLayout(scrollToActive = true) }
    }

    private fun closeColumn(column: BrowserColumn) {
        if (columns.size <= 1) return
        val index = columns.indexOf(column)
        if (index < 0) return
        destroyWebView(column.webView)
        columnContainer.removeView(column.card)
        columns.removeAt(index)
        if (activeColumnIndex >= columns.size) activeColumnIndex = columns.lastIndex
        else if (index < activeColumnIndex) activeColumnIndex--
        columns.forEachIndexed { newIndex, item -> updateColumnHeader(item, newIndex) }
        saveWorkspace()
        updateLabels()
        updateAdaptiveLayout(scrollToActive = true)
    }

    private fun selectColumn(index: Int) {
        if (columns.isEmpty()) return
        activeColumnIndex = index.coerceIn(0, columns.lastIndex)
        updateLabels()
        scrollToColumn(columns[activeColumnIndex])
        saveWorkspace()
    }

    private fun activateColumn(column: BrowserColumn) {
        val index = columns.indexOf(column)
        if (index < 0) return
        activeColumnIndex = index
        column.webView?.scrollY?.let { column.lastScrollY = it }
        scrollDistancePx = 0
        scrollDirection = 0
        updateLabels()
    }

    private fun updateAdaptiveLayout(scrollToActive: Boolean = false) {
        if (!::root.isInitialized || columns.isEmpty()) return
        val availableWidthDp = ((root.width - root.paddingLeft - root.paddingRight) / resources.displayMetrics.density).toInt().coerceAtLeast(1)
        val phoneWidth = availableWidthDp < TABLET_WIDTH_DP
        if (!phoneWidth) setPhoneNavigationVisible(true, immediate = true)
        brandWordmark.visibility = if (phoneWidth) View.GONE else View.VISIBLE
        brandContainer.layoutParams = (brandContainer.layoutParams as LinearLayout.LayoutParams).apply {
            width = if (phoneWidth) dp(30) else ViewGroup.LayoutParams.WRAP_CONTENT
        }
        phoneColumnBar.visibility = if (phoneWidth && phoneNavigationVisible) View.VISIBLE else View.GONE
        if (topBar.width > 0) {
            val params = workspaceButton.layoutParams as LinearLayout.LayoutParams
            val available = topBar.width - topBar.paddingLeft - topBar.paddingRight - brandContainer.measuredWidth - dp(56)
            val desired = (workspaceButton.paint.measureText(workspaceButton.text.toString()) / resources.displayMetrics.density).toInt() + dp(24)
            params.width = minOf(desired.coerceAtLeast(dp(96)), available.coerceAtLeast(dp(72)), dp(if (phoneWidth) 160 else 190))
            params.weight = 0f
            workspaceButton.layoutParams = params
        }
        columns.forEach { column ->
            column.header.visibility = if (phoneWidth) View.GONE else View.VISIBLE
            val width = if (phoneWidth) availableWidthDp else column.preferredWidthDp
            val params = column.card.layoutParams as? LinearLayout.LayoutParams ?: LinearLayout.LayoutParams(dp(width), -1)
            params.width = dp(width)
            params.marginEnd = if (phoneWidth) 0 else dp(TABLET_COLUMN_GUTTER_DP)
            column.card.layoutParams = params
        }
        updateLabels()
        if (scrollToActive) scrollToColumn(columns[activeColumnIndex.coerceIn(0, columns.lastIndex)], smooth = false)
    }

    private fun handleWebViewScroll(column: BrowserColumn, scrollY: Int) {
        val index = columns.indexOf(column)
        if (index != activeColumnIndex || isTabletWidth()) {
            column.lastScrollY = scrollY
            return
        }

        val now = SystemClock.uptimeMillis()
        if (now < suppressScrollUntil) {
            column.lastScrollY = scrollY
            return
        }

        val delta = scrollY - column.lastScrollY
        column.lastScrollY = scrollY
        if (kotlin.math.abs(delta) < dp(2)) return

        val direction = if (delta > 0) 1 else -1
        if (direction != scrollDirection) {
            scrollDirection = direction
            scrollDistancePx = 0
        }
        scrollDistancePx += kotlin.math.abs(delta)

        if (direction > 0 && phoneNavigationVisible && column.webView?.canScrollVertically(1) == true &&
            scrollDistancePx >= dp(PHONE_HIDE_THRESHOLD_DP)) {
            setPhoneNavigationVisible(false)
        } else if (direction < 0 && !phoneNavigationVisible && scrollDistancePx >= dp(PHONE_SHOW_THRESHOLD_DP)) {
            setPhoneNavigationVisible(true)
        }
    }

    private fun revealNavigationForInteraction() {
        if (!isTabletWidth()) setPhoneNavigationVisible(true)
    }

    private fun setPhoneNavigationVisible(visible: Boolean, immediate: Boolean = false) {
        if (!::topBar.isInitialized || !::phoneColumnBar.isInitialized) return
        phoneNavigationAnimator?.cancel()
        phoneNavigationAnimator = null
        val fullTopHeight = dp(APP_BAR_HEIGHT)
        val fullColumnHeight = dp(PHONE_COLUMN_BAR_HEIGHT)
        val currentHeight = (topBar.layoutParams.height.coerceAtLeast(0) +
            phoneColumnBar.layoutParams.height.coerceAtLeast(0))
        val targetHeight = if (visible) fullTopHeight + fullColumnHeight else 0

        if (!immediate && visible == phoneNavigationVisible && currentHeight == targetHeight) return
        phoneNavigationVisible = visible
        scrollDistancePx = 0
        scrollDirection = 0
        suppressScrollUntil = SystemClock.uptimeMillis() + PHONE_SCROLL_SETTLE_MS

        if (visible) {
            topBar.visibility = View.VISIBLE
            phoneColumnBar.visibility = View.VISIBLE
        }
        if (immediate) {
            setBarHeights(if (visible) fullTopHeight else 0, if (visible) fullColumnHeight else 0)
            finishNavigationAnimation(visible)
            return
        }

        val startTop = if (currentHeight == 0 && visible) 0 else topBar.layoutParams.height.coerceAtLeast(0)
        val startColumn = if (currentHeight == 0 && visible) 0 else phoneColumnBar.layoutParams.height.coerceAtLeast(0)
        val endTop = if (visible) fullTopHeight else 0
        val endColumn = if (visible) fullColumnHeight else 0
        val animator = ValueAnimator.ofFloat(0f, 1f).apply {
            duration = PHONE_NAV_ANIMATION_MS
            addUpdateListener { animator ->
                val fraction = animator.animatedValue as Float
                setBarHeights(
                    (startTop + (endTop - startTop) * fraction).toInt(),
                    (startColumn + (endColumn - startColumn) * fraction).toInt(),
                )
            }
            addListener(object : android.animation.AnimatorListenerAdapter() {
                override fun onAnimationEnd(animation: android.animation.Animator) {
                    if (phoneNavigationAnimator === animation) finishNavigationAnimation(visible)
                }
            })
        }
        phoneNavigationAnimator = animator
        animator.start()
    }

    private fun setBarHeights(topHeight: Int, columnHeight: Int) {
        topBar.layoutParams = topBar.layoutParams.apply { height = topHeight }
        phoneColumnBar.layoutParams = phoneColumnBar.layoutParams.apply { height = columnHeight }
    }

    private fun finishNavigationAnimation(visible: Boolean) {
        setBarHeights(if (visible) dp(APP_BAR_HEIGHT) else 0, if (visible) dp(PHONE_COLUMN_BAR_HEIGHT) else 0)
        topBar.visibility = if (visible) View.VISIBLE else View.GONE
        phoneColumnBar.visibility = if (visible) View.VISIBLE else View.GONE
        phoneNavigationAnimator = null
        columns.getOrNull(activeColumnIndex)?.webView?.let { active ->
            columns[activeColumnIndex].lastScrollY = active.scrollY
        }
        root.requestLayout()
        root.postDelayed({ columns.getOrNull(activeColumnIndex)?.webView?.let { active ->
            columns[activeColumnIndex].lastScrollY = active.scrollY
        } }, PHONE_SCROLL_SETTLE_MS)
    }

    private fun renderedWidthDp(column: BrowserColumn): Int {
        val availableWidthDp = if (::root.isInitialized && root.width > 0)
            ((root.width - root.paddingLeft - root.paddingRight) / resources.displayMetrics.density).toInt()
        else resources.configuration.screenWidthDp
        return if (availableWidthDp < TABLET_WIDTH_DP) availableWidthDp.coerceAtLeast(MIN_WIDTH_DP) else column.preferredWidthDp
    }

    private fun updateLabels() {
        if (workspaces.none { it.id == activeWorkspaceId }) return
        workspaceButton.text = "${currentWorkspace.name}  ⌄"
        phoneColumnButton.text = "${columnDisplayTitle(columns[activeColumnIndex], activeColumnIndex)}  ⌄"
        phoneColumnPosition.text = "${activeColumnIndex + 1}/${columns.size}"
        phoneColumnPosition.setTextColor(palette.muted)
        phoneColumnButton.contentDescription = "${columnDisplayTitle(columns[activeColumnIndex], activeColumnIndex)}, column ${activeColumnIndex + 1} of ${columns.size}, choose column"
        columns.getOrNull(activeColumnIndex)?.webView?.scrollY?.let { columns[activeColumnIndex].lastScrollY = it }
        columns.forEachIndexed { index, column -> updateColumnHeader(column, index) }
    }

    private fun updateColumnHeader(column: BrowserColumn, index: Int = columns.indexOf(column)) {
        column.title.text = columnDisplayTitle(column, index)
        column.card.setBackgroundColor(palette.surface)
        column.title.setTextColor(if (index == activeColumnIndex) palette.text else palette.muted)
        column.menuButton.setTextColor(palette.muted)
        column.menuButton.background = null
        columnContainer.invalidate()
    }

    private fun columnDisplayTitle(column: BrowserColumn, index: Int): String =
        column.customTitle.ifBlank { "Column ${index + 1}" }

    private fun scrollToColumn(column: BrowserColumn, smooth: Boolean = true) {
        horizontalScroll.post {
            if (columns.none { it === column }) return@post
            if (smooth) horizontalScroll.smoothScrollTo(column.card.left, 0)
            else horizontalScroll.scrollTo(column.card.left, 0)
        }
    }

    private fun applyTheme() {
        val wasDark = palette.dark
        palette = when (themeChoice) {
            THEME_LIGHT -> Palette.light()
            THEME_DARK -> Palette.dark()
            else -> if (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES) Palette.dark() else Palette.light()
        }
        window.statusBarColor = palette.bar
        window.navigationBarColor = palette.bar
        window.decorView.systemUiVisibility = if (palette.dark) 0 else
            (View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR or View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            window.isStatusBarContrastEnforced = false
            window.isNavigationBarContrastEnforced = false
        }
        if (!::root.isInitialized) return
        root.setBackgroundColor(palette.bar)
        brandMark.background = rounded(palette.accentStrong, dp(6))
        brandWordmark.setTextColor(palette.text)
        topBar.setBackgroundColor(palette.bar)
        workspaceButton.setTextColor(palette.text)
        workspaceButton.background = null
        appMenuButton.setTextColor(palette.muted)
        appMenuButton.background = null
        phoneColumnBar.setBackgroundColor(palette.bar)
        for (index in 0 until phoneColumnBar.childCount) {
            val button = phoneColumnBar.getChildAt(index) as? TextView ?: continue
            button.setTextColor(if (button === phoneColumnButton) palette.text else palette.muted)
            button.background = null
        }
        phoneColumnPosition.setTextColor(palette.muted)
        horizontalScroll.setBackgroundColor(palette.canvas)
        columns.forEach {
            updateColumnHeader(it)
            if (palette.dark != wasDark) it.webView?.postInvalidateOnAnimation()
        }
    }

    private fun setThemeChoice(choice: String) {
        themeChoice = choice
        preferences().edit().putString(KEY_THEME, choice).apply()
        applyTheme()
    }

    private fun newPopup(anchor: View): PopupMenu {
        revealNavigationForInteraction()
        return PopupMenu(themeContext(), anchor).apply { setOnDismissListener { saveWorkspace() } }
    }

    private fun themeContext(): Context = android.view.ContextThemeWrapper(
        this,
        if (palette.dark) android.R.style.Theme_Material else android.R.style.Theme_Material_Light,
    ).apply { theme.applyStyle(if (palette.dark) R.style.PolydeckAccentDark else R.style.PolydeckAccentLight, true) }

    private fun dialogBuilder(): AlertDialog.Builder {
        revealNavigationForInteraction()
        return AlertDialog.Builder(
            android.view.ContextThemeWrapper(
                this,
                if (palette.dark) android.R.style.Theme_Material_Dialog_Alert else android.R.style.Theme_Material_Light_Dialog_Alert,
            ).apply { theme.applyStyle(if (palette.dark) R.style.PolydeckAccentDark else R.style.PolydeckAccentLight, true) }
        )
    }

    private fun textButton(label: String, role: UiRole): TextView = TextView(this).apply {
        text = label
        gravity = Gravity.CENTER
        minHeight = dp(44)
        minWidth = dp(44)
        textSize = 13f
        setTextColor(if (role == UiRole.SELECTED) palette.text else palette.muted)
        background = null
        isClickable = true
        isFocusable = true
        setPadding(dp(8), dp(2), dp(8), dp(2))
    }

    private fun rounded(fill: Int, radius: Int, stroke: Int? = null): GradientDrawable = GradientDrawable().apply {
        setColor(fill)
        cornerRadius = radius.toFloat()
        if (stroke != null) setStroke(dp(1), stroke)
    }

    private fun profileName(id: String): String = profiles.firstOrNull { it.id == id }?.name ?: "Default"
    private fun profileSuffix(id: String): String = " · ${profileName(id)}"
    private fun preferences() = getSharedPreferences(PREFS, MODE_PRIVATE)
    private fun isTabletWidth(): Boolean = lastWindowWidthDp >= TABLET_WIDTH_DP
    private fun dp(value: Int): Int = (value * resources.displayMetrics.density).toInt()
    private fun showMessage(message: String) = Toast.makeText(this, message, Toast.LENGTH_SHORT).show()
    private fun themeTitle(theme: String) = if (themeChoice == theme) "✓ ${theme.replaceFirstChar { it.uppercase() }}" else theme.replaceFirstChar { it.uppercase() }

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

    private fun saveProfiles() {
        val values = JSONArray()
        profiles.forEach { values.put(JSONObject().put("id", it.id).put("name", it.name)) }
        preferences().edit().putString(KEY_PROFILES, values.toString()).apply()
    }

    private data class Palette(
        val dark: Boolean,
        val canvas: Int,
        val bar: Int,
        val surface: Int,
        val selected: Int,
        val text: Int,
        val muted: Int,
        val line: Int,
        val accent: Int,
        val accentStrong: Int,
        val accentWash: Int,
    ) {
        companion object {
            fun light() = Palette(false, Color.rgb(244,245,247), Color.WHITE, Color.WHITE, Color.rgb(232,238,247), Color.rgb(32,36,42), Color.rgb(97,106,118), Color.rgb(214,219,226), Color.rgb(47,111,219), Color.rgb(32,86,179), Color.rgb(234,242,255))
            fun dark() = Palette(true, Color.rgb(23,26,31), Color.rgb(32,36,42), Color.rgb(36,41,48), Color.rgb(38,59,88), Color.rgb(237,240,244), Color.rgb(169,177,189), Color.rgb(58,65,74), Color.rgb(145,186,255), Color.rgb(145,186,255), Color.rgb(38,59,88))
        }
    }

    private data class BrowserProfile(val id: String, val name: String)
    private data class ColumnSpec(
        var url: String = "",
        var widthDp: Int = DEFAULT_WIDTH_DP,
        var profileId: String = DEFAULT_PROFILE,
        var title: String = "",
    )
    private data class Workspace(val id: String, var name: String, val columns: MutableList<ColumnSpec>, var activeColumn: Int = 0)
    private enum class UiRole { NORMAL, SELECTED }
    private data class BrowserColumn(
        val card: LinearLayout,
        val header: LinearLayout,
        val title: TextView,
        val profileBadge: TextView,
        val menuButton: TextView,
        val frame: FrameLayout,
        var preferredWidthDp: Int,
        var profileId: String,
        var customTitle: String = "",
        var url: String = "",
        var webView: WebView? = null,
        var lastScrollY: Int = 0,
    )

    companion object {
        private const val PREFS = "polydeck_android"
        private const val KEY_COLUMNS = "columns"
        private const val KEY_PROFILES = "profiles"
        private const val KEY_WORKSPACES = "workspaces_v1"
        private const val KEY_ACTIVE_WORKSPACE = "active_workspace"
        private const val KEY_THEME = "theme"
        private const val STATE_WEBVIEWS = "webview_states"
        private const val STATE_ACTIVE_COLUMN = "active_column"
        private const val STATE_ACTIVE_WORKSPACE = "active_workspace_state"
        private const val DEFAULT_PROFILE = "polydeck-default"
        private const val DEBUG_ASSET_HOST = "appassets.androidplatform.net"
        private const val PROFILE_PREFIX = "polydeck-"
        private const val DEFAULT_WORKSPACE_ID = "polydeck-personal"
        private const val DEFAULT_WIDTH_DP = 440
        private const val MIN_WIDTH_DP = 280
        private const val MAX_WIDTH_DP = 640
        private const val TABLET_WIDTH_DP = 600
        private const val COLUMN_HEADER_HEIGHT = 44
        private const val TABLET_COLUMN_GUTTER_DP = 1
        private const val APP_BAR_HEIGHT = 48
        private const val PHONE_COLUMN_BAR_HEIGHT = 48
        private const val PHONE_HIDE_THRESHOLD_DP = 30
        private const val PHONE_SHOW_THRESHOLD_DP = 22
        private const val PHONE_NAV_ANIMATION_MS = 140L
        private const val PHONE_SCROLL_SETTLE_MS = 420L
        private const val MAX_PROFILE_NAME_LENGTH = 32
        private const val MAX_COLUMNS = 8
        private const val THEME_SYSTEM = "system"
        private const val THEME_LIGHT = "light"
        private const val THEME_DARK = "dark"
        private const val WORKSPACE_MENU_BASE = 1000
        private const val COLUMN_MENU_BASE = 2000
        private const val MENU_ADD_COLUMN = 10
        private const val MENU_NEW_WORKSPACE = 11
        private const val MENU_RENAME_WORKSPACE = 12
        private const val MENU_NEW_PROFILE = 13
        private const val MENU_THEME_SYSTEM = 14
        private const val MENU_THEME_LIGHT = 15
        private const val MENU_THEME_DARK = 16
        private const val MENU_DELETE_WORKSPACE = 17
        private const val MENU_OPEN_URL = 20
        private const val MENU_BACK = 21
        private const val MENU_FORWARD = 22
        private const val MENU_RELOAD = 23
        private const val MENU_PROFILE = 24
        private const val MENU_COLUMN_WIDTH = 25
        private const val MENU_CLOSE_COLUMN = 26
        private const val MENU_EDIT_COLUMN = 27
        private const val MENU_DUPLICATE_COLUMN = 28
        private const val MENU_MOVE_COLUMN_LEFT = 29
        private const val MENU_MOVE_COLUMN_RIGHT = 30
    }

    private class ColumnScrollView(context: Context) : HorizontalScrollView(context) {
        override fun onInterceptTouchEvent(ev: android.view.MotionEvent): Boolean {
            if (ev.action == android.view.MotionEvent.ACTION_DOWN) {
                val child = getChildAt(0) ?: return false
                val localY = ev.y
                if (localY > child.context.resources.displayMetrics.density * COLUMN_HEADER_HEIGHT) return false
            }
            return super.onInterceptTouchEvent(ev)
        }

        companion object { private const val COLUMN_HEADER_HEIGHT = 38 }
    }
}
