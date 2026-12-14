package com.polydeck.plus

import android.app.Activity
import android.app.AlertDialog
import android.content.Context
import android.content.ClipData
import android.content.ClipboardManager
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.Rect
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.window.OnBackInvokedCallback
import android.window.OnBackInvokedDispatcher
import android.animation.ValueAnimator
import android.view.Gravity
import android.widget.ImageView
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
import android.widget.CheckBox
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.PopupMenu
import android.widget.RadioButton
import android.widget.RadioGroup
import android.widget.SeekBar
import android.widget.TextView
import android.widget.Toast
import androidx.webkit.ProfileStore
import androidx.webkit.WebViewAssetLoader
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import androidx.webkit.WebSettingsCompat
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.util.UUID
import java.util.ArrayDeque
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong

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
    private lateinit var brandMark: ImageView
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
    private var activeColumnId: String? = null
    private var activeWorkspaceId = ""
    private var themeChoice = THEME_SYSTEM
    private var palette = Palette.light()
    private var lastWindowWidthDp = -1
    private var phoneNavigationVisible = true
    private var phoneNavigationAnimator: ValueAnimator? = null
    private var scrollDirection = 0
    private var scrollDistancePx = 0
    private var suppressScrollUntil = 0L
    private val rewindHandler = android.os.Handler(android.os.Looper.getMainLooper())
    private var activeRewind: RewindOperation? = null
    private val filterUpdateRunning = AtomicBoolean(false)
    private val filterEngineInitDone = AtomicBoolean(false)
    private val blockedRequestCount = AtomicLong(0)
    private val systemBackCallback = OnBackInvokedCallback { navigateBackOrFinish() }
    private var viewportDiagnosticsEnabled = false
    private val viewportDiagnostics = ArrayDeque<String>()

    private val currentWorkspace: Workspace
        get() = workspaces.first { it.id == activeWorkspaceId }

    override fun onCreate(savedInstanceState: Bundle?) {
        themeChoice = preferences().getString(KEY_THEME, THEME_SYSTEM) ?: THEME_SYSTEM
        setTheme(activityThemeResource(effectiveDarkMode()))
        super.onCreate(savedInstanceState)
        window.setSoftInputMode(android.view.WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE)
        multiProfileAvailable = WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)
        profileStore = if (multiProfileAvailable) ProfileStore.getInstance() else null
        loadProfiles()
        loadWorkspaces()
        initializeFilterEngine()
        buildShell()
        applyTheme()
        restoreActiveWorkspace(savedInstanceState)
        if (Build.VERSION.SDK_INT >= 33) {
            onBackInvokedDispatcher.registerOnBackInvokedCallback(
                OnBackInvokedDispatcher.PRIORITY_DEFAULT, systemBackCallback,
            )
        }
    }

    private fun navigateBackOrFinish() {
        if (activeRewind != null) {
            cancelRewind("cancelled")
            return
        }
        val webView = columns.getOrNull(activeColumnIndex)?.webView
        if (webView?.canGoBack() == true) webView.goBack() else finish()
    }

    @Suppress("DEPRECATION")
    override fun onBackPressed() {
        navigateBackOrFinish()
    }

    override fun onResume() {
        super.onResume()
        columns.forEach { it.webView?.onResume() }
        maybeAutoUpdateFilterLists()
    }

    override fun onPause() {
        cancelRewind("application paused")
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
        if (Build.VERSION.SDK_INT >= 33) {
            onBackInvokedDispatcher.unregisterOnBackInvokedCallback(systemBackCallback)
        }
        cancelRewind("application closed")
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
        brandMark = ImageView(this).apply {
            setImageResource(R.mipmap.ic_launcher_foreground)
            scaleType = ImageView.ScaleType.FIT_CENTER
            contentDescription = "Polydeck+"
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
            onViewportDiagnostic = { detail ->
                if (isDebugBuild()) android.util.Log.d("PolydeckViewport", detail)
                recordViewportDiagnostic(detail)
            }
            onViewportChanged = { x, oldX, expected ->
                val selectedId = activeColumnId
                val selected = columns.firstOrNull { it.id == selectedId }
                val targetX = selected?.card?.left
                val aligned = targetX == null || kotlin.math.abs(x - targetX) <= dp(2)
                onViewportDiagnostic?.invoke(
                    "viewport x=$oldX->$x selected=$selectedId target=$targetX " +
                        "source=${if (expected || aligned) "explicit-or-aligned" else "unrequested"}"
                )
                if (!isTabletWidth() && !expected && !aligned && selected != null) {
                    post {
                        if (!isTabletWidth() && activeColumnId == selected.id && columns.any { it === selected }) {
                            scrollToColumn(selected, smooth = false)
                        }
                    }
                }
            }
            setOnTouchListener { _, event ->
                if (event.action == android.view.MotionEvent.ACTION_DOWN) {
                    // Phone paging is handled by the WebView's direction-locked swipe recognizer.
                    // The parent must not steal a touch from the top of a phone webpage merely
                    // because the tablet-only column header is hidden.
                    val onTabletHeader = isTabletWidth() && event.y <= dp(COLUMN_HEADER_HEIGHT)
                    if (!onTabletHeader) requestDisallowInterceptTouchEvent(true)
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
        activeColumnId = columns[activeColumnIndex].id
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
                        filterPolicy = record.optString("filterPolicy", FILTER_INHERIT),
                        id = record.optString("id").ifBlank { UUID.randomUUID().toString() },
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
            currentWorkspace.columns.add(ColumnSpec(currentUrl, column.preferredWidthDp, column.profileId, column.customTitle, column.filterPolicy, column.id))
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
                    .put("id", column.id)
                    .put("url", column.url)
                    .put("width", column.widthDp)
                    .put("profile", column.profileId)
                    .put("title", column.title)
                    .put("filterPolicy", column.filterPolicy))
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
        val column = BrowserColumn(card, header, label, profileBadge, menuButton, frame, width, spec.profileId, spec.title, spec.url, spec.filterPolicy, id = spec.id)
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
            applyWebViewAppearance(this)
            webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean =
                    request.url.scheme !in setOf("http", "https", "about")

                override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? {
                    val isDebuggable = (applicationInfo.flags and android.content.pm.ApplicationInfo.FLAG_DEBUGGABLE) != 0
                    if (isDebuggable && request.url.host == DEBUG_ASSET_HOST) {
                        return debugAssetLoader.shouldInterceptRequest(request.url)
                    }
                    if (shouldBlockRequest(column, request)) {
                        blockedRequestCount.incrementAndGet()
                        return WebResourceResponse("text/plain", "utf-8", 403, "Blocked", mapOf("Cache-Control" to "no-store"), ByteArrayInputStream(ByteArray(0)))
                    }
                    return super.shouldInterceptRequest(view, request)
                }

                override fun onPageStarted(view: WebView, url: String?, favicon: android.graphics.Bitmap?) {
                    super.onPageStarted(view, url, favicon)
                    cancelRewindForColumn(column, "page navigation")
                    url?.takeUnless { it == "about:blank" }?.let { column.url = it }
                    if (column.webView === view) saveWorkspace()
                }

                override fun doUpdateVisitedHistory(view: WebView, url: String?, isReload: Boolean) {
                    super.doUpdateVisitedHistory(view, url, isReload)
                    url?.takeUnless { it == "about:blank" }?.let { column.url = it }
                    if (column.webView === view) saveWorkspace()
                }

                override fun onPageFinished(view: WebView, url: String?) {
                    super.onPageFinished(view, url)
                    if (!url.isNullOrBlank()) applyCosmeticFilters(column, view, url)
                }
            }
            setBackgroundColor(palette.surface)
            var swipeStartX = 0f
            var swipeStartY = 0f
            var swipeCandidate = false
            var swipeDirection = 0 // 0 undecided, 1 horizontal, 2 vertical
            setOnTouchListener { view, event ->
                when (event.actionMasked) {
                    android.view.MotionEvent.ACTION_DOWN -> {
                        activateColumn(column)
                        swipeStartX = event.x
                        swipeStartY = event.y
                        swipeDirection = 0
                        val edge = dp(32)
                        swipeCandidate = lastWindowWidthDp < TABLET_WIDTH_DP &&
                            event.x > edge && event.x < view.width - edge
                    }
                    android.view.MotionEvent.ACTION_MOVE -> if (swipeCandidate && swipeDirection == 0) {
                        val dx = kotlin.math.abs(event.x - swipeStartX)
                        val dy = kotlin.math.abs(event.y - swipeStartY)
                        val slop = android.view.ViewConfiguration.get(view.context).scaledTouchSlop
                        if (dy > slop && dy >= dx * 1.2f) swipeDirection = 2
                        else if (dx > slop && dx >= dy * 1.5f) swipeDirection = 1
                        if (isDebugBuild() && swipeDirection != 0) {
                            android.util.Log.d("PolydeckGesture", "gesture=${if (swipeDirection == 1) "horizontal" else "vertical"}; column=${column.id}; dx=$dx; dy=$dy; viewport=${horizontalScroll.scrollX}; source=user")
                        }
                        if (swipeDirection != 0) {
                            recordViewportDiagnostic("gesture=${if (swipeDirection == 1) "horizontal" else "vertical"}; column=${column.id}; dx=$dx; dy=$dy; viewport=${horizontalScroll.scrollX}; source=user")
                        }
                    }
                    android.view.MotionEvent.ACTION_POINTER_DOWN -> {
                        swipeCandidate = false
                        swipeDirection = 0
                    }
                    android.view.MotionEvent.ACTION_UP -> {
                        val dx = event.x - swipeStartX
                        val slop = android.view.ViewConfiguration.get(view.context).scaledTouchSlop * 2
                        if (swipeCandidate && swipeDirection == 1 && kotlin.math.abs(dx) > slop) {
                            val direction = if (dx > 0) -1 else 1
                            if (!view.canScrollHorizontally(direction)) {
                                selectColumn(activeColumnIndex + if (dx > 0) -1 else 1)
                            }
                        }
                        swipeCandidate = false
                        swipeDirection = 0
                    }
                    android.view.MotionEvent.ACTION_CANCEL -> {
                        swipeCandidate = false
                        swipeDirection = 0
                    }
                }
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
        popup.menu.add(Menu.NONE, MENU_FILTER_SETTINGS, 1, "Ad & tracker blocking…")
        popup.menu.add(Menu.NONE, MENU_NEW_WORKSPACE, 1, "New workspace")
        popup.menu.add(Menu.NONE, MENU_RENAME_WORKSPACE, 2, "Rename workspace")
        popup.menu.add(Menu.NONE, MENU_DELETE_WORKSPACE, 3, "Delete workspace…").isEnabled = workspaces.size > 1
        popup.menu.add(Menu.NONE, MENU_NEW_PROFILE, 4, "Create browser profile")
        popup.menu.add(Menu.NONE, MENU_APPEARANCE, 5, "Appearance…")
        popup.menu.add(
            Menu.NONE,
            MENU_VIEWPORT_DIAGNOSTICS,
            6,
            if (viewportDiagnosticsEnabled) "Stop viewport diagnostics" else "Start viewport diagnostics",
        )
        popup.menu.add(Menu.NONE, MENU_COPY_VIEWPORT_DIAGNOSTICS, 7, "Copy viewport diagnostic report")
            .isEnabled = viewportDiagnostics.isNotEmpty()
        popup.setOnMenuItemClickListener { item ->
            when (item.itemId) {
                MENU_ADD_COLUMN -> addColumn()
                MENU_FILTER_SETTINGS -> showFilterSettings()
                MENU_NEW_WORKSPACE -> promptNewWorkspace()
                MENU_RENAME_WORKSPACE -> promptRenameWorkspace()
                MENU_DELETE_WORKSPACE -> confirmDeleteWorkspace()
                MENU_NEW_PROFILE -> promptCreateProfile()
                MENU_APPEARANCE -> showAppearanceSettings()
                MENU_VIEWPORT_DIAGNOSTICS -> setViewportDiagnosticsEnabled(!viewportDiagnosticsEnabled)
                MENU_COPY_VIEWPORT_DIAGNOSTICS -> copyViewportDiagnosticReport()
            }
            true
        }
        popup.show()
    }

    private fun recordViewportDiagnostic(detail: String) {
        if (!viewportDiagnosticsEnabled) return
        if (viewportDiagnostics.size >= MAX_VIEWPORT_DIAGNOSTICS) viewportDiagnostics.removeFirst()
        viewportDiagnostics.addLast("${SystemClock.uptimeMillis()} $detail")
    }

    private fun setViewportDiagnosticsEnabled(enabled: Boolean) {
        viewportDiagnosticsEnabled = enabled
        if (enabled) {
            viewportDiagnostics.clear()
            recordViewportDiagnostic("recording started selected=$activeColumnId viewport=${horizontalScroll.scrollX}")
        } else {
            recordViewportDiagnostic("recording stopped selected=$activeColumnId viewport=${horizontalScroll.scrollX}")
        }
        showMessage(if (enabled) "Viewport diagnostics started. Reproduce the issue, then copy the report from the app menu." else "Viewport diagnostics stopped.")
    }

    private fun copyViewportDiagnosticReport() {
        if (viewportDiagnostics.isEmpty()) {
            showMessage("No viewport diagnostic events have been recorded.")
            return
        }
        val report = viewportDiagnostics.joinToString("\n")
        (getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(
            ClipData.newPlainText("Polydeck+ viewport diagnostics", report)
        )
        showMessage("Viewport report copied. It contains no website URLs or page content.")
    }

    private fun initializeFilterEngine() {
        Thread {
            val files = filterListFiles()
            val loaded = if (files.first.isFile && files.second.isFile) {
                runCatching {
                    val ads = files.first.readText()
                    val trackers = files.second.readText()
                    validListPair(ads, trackers) && AndroidFilter.initialize(ads, trackers)
                }.getOrDefault(false)
            } else false
            val debug = (applicationInfo.flags and android.content.pm.ApplicationInfo.FLAG_DEBUGGABLE) != 0
            val ready = if (debug) runCatching { AndroidFilter.initializeDebugFixture() }.getOrDefault(false)
                else loaded || runCatching { AndroidFilter.initializeBundled() }.getOrDefault(false)
            runOnUiThread {
                filterEngineInitDone.set(true)
                if (ready) columns.forEach { column ->
                    column.webView?.url?.let { url -> applyCosmeticFilters(column, column.webView!!, url) }
                }
                if (!ready && (filterAdsEnabled() || filterTrackersEnabled())) {
                    showMessage("Ad and tracker filtering could not be initialized; requests are allowed.")
                }
                maybeAutoUpdateFilterLists()
            }
        }.apply { name = "polydeck-filter-init" }.start()
    }

    private fun applyCosmeticFilters(column: BrowserColumn, view: WebView, pageUrl: String) {
        if (view.url != pageUrl) return
        val origin = canonicalOrigin(pageUrl) ?: return
        val (adsEnabled, _) = effectiveFilterSwitches(column)
        val css = if (adsEnabled && origin !in filterExceptions() && AndroidFilter.isAvailable()) {
            runCatching { AndroidFilter.nativeCosmeticStylesheet(pageUrl) }.getOrDefault("")
        } else ""
        val payload = JSONObject().put("css", css).put("url", pageUrl).toString()
        view.evaluateJavascript("(function(p){if(window.top!==window||window.location.href!==p.url)return;var s=document.getElementById('polydeck-filtered-elements');if(!p.css){if(s)s.remove();return}if(!s){s=document.createElement('style');s.id='polydeck-filtered-elements';s.setAttribute('data-polydeck-owned','');(document.head||document.documentElement).appendChild(s)}s.textContent=p.css})($payload)", null)
    }

    private fun applyCosmeticFiltersToOpenColumns() {
        columns.forEach { column ->
            column.webView?.let { view -> view.url?.let { applyCosmeticFilters(column, view, it) } }
        }
    }

    private fun filterListFiles(): Pair<java.io.File, java.io.File> {
        val directory = java.io.File(filesDir, "filter-lists").apply { mkdirs() }
        return java.io.File(directory, "easylist.txt") to java.io.File(directory, "easyprivacy.txt")
    }

    private fun showFilterSettings() {
        revealNavigationForInteraction()
        val body = LinearLayout(themeContext()).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(8), dp(20), dp(4))
        }
        fun option(label: String, key: String): CheckBox = CheckBox(themeContext()).apply {
            text = label
            isChecked = preferences().getBoolean(key, false)
            minHeight = dp(48)
        }.also { body.addView(it, LinearLayout.LayoutParams(-1, -2)) }
        val ads = option("Block ads", KEY_BLOCK_ADS)
        val trackers = option("Block trackers", KEY_BLOCK_TRACKERS)
        val automatic = option("Update filter lists automatically", KEY_AUTO_UPDATE_FILTERS)
        val details = TextView(themeContext()).apply {
            val updateNote = preferences().getString(KEY_FILTER_UPDATE_NOTE, null)
            text = "EasyList + EasyPrivacy · ${filterListVersion()}\n${blockedRequestCount.get()} requests blocked this session" +
                (updateNote?.let { "\n$it" } ?: "")
            textSize = 12f
            setTextColor(palette.muted)
            setPadding(0, dp(8), 0, dp(4))
        }
        body.addView(details)
        dialogBuilder().setTitle("Ad & tracker blocking")
            .setView(body)
            .setNegativeButton("Cancel", null)
            .setNeutralButton("Update lists", null)
            .setPositiveButton("Save") { _, _ ->
                preferences().edit()
                    .putBoolean(KEY_BLOCK_ADS, ads.isChecked)
                    .putBoolean(KEY_BLOCK_TRACKERS, trackers.isChecked)
                    .putBoolean(KEY_AUTO_UPDATE_FILTERS, automatic.isChecked)
                    .apply()
                applyCosmeticFiltersToOpenColumns()
                if (automatic.isChecked) maybeAutoUpdateFilterLists()
            }
            .create().apply {
                setOnShowListener {
                    getButton(AlertDialog.BUTTON_NEUTRAL).setOnClickListener {
                        updateFilterLists(manual = true)
                    }
                }
                show()
            }
    }

    private fun showAppearanceSettings() {
        revealNavigationForInteraction()
        val body = LinearLayout(themeContext()).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(4), dp(20), dp(4))
        }
        val themeGroup = RadioGroup(themeContext()).apply { orientation = RadioGroup.VERTICAL }
        val themeOptions = listOf(
            THEME_SYSTEM to "System",
            THEME_LIGHT to "Light",
            THEME_DARK to "Dark",
        )
        themeOptions.forEach { (value, title) ->
            themeGroup.addView(RadioButton(themeContext()).apply {
                id = View.generateViewId()
                text = title
                tag = value
                isChecked = themeChoice == value
                minHeight = dp(48)
            })
        }
        body.addView(themeGroup, LinearLayout.LayoutParams(-1, -2))
        val darkenContent = CheckBox(themeContext()).apply {
            text = "Darken website content"
            isChecked = preferences().getBoolean(KEY_DARKEN_WEBSITE_CONTENT, true)
            minHeight = dp(48)
        }
        body.addView(darkenContent, LinearLayout.LayoutParams(-1, -2))
        val description = TextView(themeContext()).apply {
            text = "Automatically darken websites without native dark themes when Dark mode is active." +
                if (algorithmicDarkeningSupported()) "" else "\nThis WebView version does not support automatic darkening."
            textSize = 13f
            setTextColor(palette.muted)
            setPadding(dp(4), 0, dp(4), dp(8))
        }
        body.addView(description)
        dialogBuilder().setTitle("Appearance").setView(body)
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Save") { _, _ ->
                val selectedTheme = themeGroup.findViewById<RadioButton>(themeGroup.checkedRadioButtonId)
                    ?.tag as? String ?: themeChoice
                preferences().edit()
                    .putString(KEY_THEME, selectedTheme)
                    .putBoolean(KEY_DARKEN_WEBSITE_CONTENT, darkenContent.isChecked)
                    .apply()
                themeChoice = selectedTheme
                applyTheme()
            }
            .show()
    }

    private fun maybeAutoUpdateFilterLists() {
        if (!filterEngineInitDone.get()) return
        if (!preferences().getBoolean(KEY_AUTO_UPDATE_FILTERS, false)) return
        val last = preferences().getLong(KEY_FILTER_UPDATED_AT, 0L)
        if (System.currentTimeMillis() - last >= FILTER_UPDATE_INTERVAL_MS) updateFilterLists(manual = false)
    }

    private fun updateFilterLists(manual: Boolean) {
        if (!filterUpdateRunning.compareAndSet(false, true)) {
            if (manual) showMessage("A filter-list update is already running.")
            return
        }
        if (manual) showMessage("Updating EasyList and EasyPrivacy…")
        Thread {
            var success = false
            var failureNote: String? = null
            try {
                val ads = downloadFilterList(EASYLIST_URL, "EasyList")
                val trackers = downloadFilterList(EASYPRIVACY_URL, "EasyPrivacy")
                if (!validListPair(ads, trackers) || !AndroidFilter.initialize(ads, trackers)) {
                    error("The downloaded filter lists could not be activated.")
                }
                val files = filterListFiles()
                atomicWrite(files.first, ads)
                atomicWrite(files.second, trackers)
                preferences().edit()
                    .putString(KEY_FILTER_VERSION, listMetadata(ads)["Version"])
                    .putLong(KEY_FILTER_UPDATED_AT, System.currentTimeMillis())
                    .putString(KEY_FILTER_UPDATE_NOTE, "Filter lists updated successfully.")
                    .apply()
                success = true
            } catch (error: Exception) {
                // Keep the last working engine and stored list generation.
                failureNote = when (error) {
                    is java.net.UnknownHostException -> "Update unavailable: network could not reach the list service."
                    is javax.net.ssl.SSLException -> "Update unavailable: secure connection failed."
                    is java.io.IOException -> "Update failed while downloading the lists."
                    else -> "Update failed validation or activation; prior lists remain active."
                }
                preferences().edit().putString(KEY_FILTER_UPDATE_NOTE, failureNote).apply()
            } finally {
                filterUpdateRunning.set(false)
            }
            if (manual) runOnUiThread {
                showMessage(if (success) "Filter lists updated." else failureNote ?: "Filter-list update failed; the previous lists remain active.")
            }
            if (success) runOnUiThread { applyCosmeticFiltersToOpenColumns() }
        }.apply { name = "polydeck-filter-updater" }.start()
    }

    private fun downloadFilterList(address: String, expectedTitle: String): String {
        val connection = (URL(address).openConnection() as HttpURLConnection).apply {
            connectTimeout = 15_000
            readTimeout = 30_000
            instanceFollowRedirects = true
            setRequestProperty("User-Agent", "PolydeckPlus-Android")
        }
        try {
            connection.connect()
            check(connection.url.protocol == "https" && connection.responseCode == HttpURLConnection.HTTP_OK)
            check(connection.contentLengthLong in -1..MAX_FILTER_LIST_BYTES.toLong())
            val output = ByteArrayOutputStream()
            connection.inputStream.use { input ->
                val buffer = ByteArray(32 * 1024)
                while (true) {
                    val count = input.read(buffer)
                    if (count < 0) break
                    check(output.size() + count <= MAX_FILTER_LIST_BYTES)
                    output.write(buffer, 0, count)
                }
            }
            val text = output.toString(Charsets.UTF_8.name())
            val metadata = listMetadata(text)
            check(text.startsWith("[Adblock Plus ") && metadata["Title"] == expectedTitle)
            check(metadata["Version"]?.matches(Regex("[0-9]{1,32}")) == true)
            check(metadata["Commit"]?.matches(Regex("[0-9a-fA-F]{40}")) == true)
            return text
        } finally { connection.disconnect() }
    }

    private fun listMetadata(text: String): Map<String, String> = text.lineSequence().take(32)
        .mapNotNull { line ->
            val match = Regex("^! (Title|Version|Commit):\\s*(.*)$").matchEntire(line) ?: return@mapNotNull null
            match.groupValues[1] to match.groupValues[2].trim()
        }.toMap()

    private fun validListPair(ads: String, trackers: String): Boolean {
        if (ads.length > MAX_FILTER_LIST_BYTES || trackers.length > MAX_FILTER_LIST_BYTES) return false
        val a = listMetadata(ads)
        val t = listMetadata(trackers)
        return ads.startsWith("[Adblock Plus ") && trackers.startsWith("[Adblock Plus ") &&
            a["Title"] == "EasyList" && t["Title"] == "EasyPrivacy" &&
            a["Version"]?.matches(Regex("[0-9]{1,32}")) == true && a["Version"] == t["Version"] &&
            a["Commit"]?.matches(Regex("[0-9a-fA-F]{40}")) == true && a["Commit"]?.equals(t["Commit"], true) == true
    }

    private fun atomicWrite(destination: java.io.File, text: String) {
        val temporary = java.io.File(destination.parentFile, destination.name + ".new")
        temporary.writeText(text, Charsets.UTF_8)
        if (!temporary.renameTo(destination)) {
            destination.delete()
            check(temporary.renameTo(destination))
        }
    }

    private fun filterListVersion(): String = preferences().getString(KEY_FILTER_VERSION, null)?.let { "updated $it" } ?: "bundled snapshots"
    private fun filterAdsEnabled() = preferences().getBoolean(KEY_BLOCK_ADS, false)
    private fun filterTrackersEnabled() = preferences().getBoolean(KEY_BLOCK_TRACKERS, false)

    private fun effectiveFilterSwitches(column: BrowserColumn): Pair<Boolean, Boolean> = when (column.filterPolicy) {
        FILTER_FORCE_ENABLED -> true to true
        FILTER_FORCE_DISABLED -> false to false
        else -> filterAdsEnabled() to filterTrackersEnabled()
    }

    private fun shouldBlockRequest(column: BrowserColumn, request: WebResourceRequest): Boolean {
        if (!AndroidFilter.isAvailable()) return false
        val url = request.url.toString()
        if (request.url.scheme !in setOf("http", "https")) return false
        val (ads, trackers) = effectiveFilterSwitches(column)
        if (!ads && !trackers) return false
        val referer = request.requestHeaders.entries.firstOrNull { it.key.equals("Referer", true) }?.value
        val source = referer ?: column.url
        val origin = canonicalOrigin(source) ?: return false
        if (origin in filterExceptions()) return false
        val accept = request.requestHeaders.entries.firstOrNull { it.key.equals("Accept", true) }?.value.orEmpty().lowercase()
        val path = request.url.path.orEmpty().lowercase()
        val type = when {
            request.isForMainFrame -> "document"
            accept.contains("image/") -> "image"
            accept.contains("text/css") || path.endsWith(".css") -> "stylesheet"
            accept.contains("font/") || listOf(".woff", ".ttf", ".otf").any(path::endsWith) -> "font"
            accept.contains("audio/") || accept.contains("video/") || listOf(".mp4", ".webm", ".mp3").any(path::endsWith) -> "media"
            path.endsWith(".js") || path.endsWith(".mjs") -> "script"
            accept.contains("json") || accept.contains("xml") -> "xmlhttprequest"
            else -> "other"
        }
        return AndroidFilter.nativeShouldBlock(url, source, type, request.method, ads, trackers)
    }

    private fun canonicalOrigin(value: String): String? = runCatching {
        val uri = Uri.parse(value)
        val scheme = uri.scheme?.lowercase() ?: return null
        val host = uri.host?.lowercase() ?: return null
        if (scheme !in setOf("http", "https") || host.isBlank() || uri.userInfo != null) return null
        val port = uri.port
        "$scheme://$host" + if (port != -1 && port != (if (scheme == "https") 443 else 80)) ":$port" else ""
    }.getOrNull()

    private fun filterExceptions(): Set<String> = runCatching {
        val entries = JSONArray(preferences().getString(KEY_FILTER_EXCEPTIONS, "[]"))
        (0 until entries.length()).mapNotNull { entries.optString(it).takeIf(String::isNotBlank) }.toSet()
    }.getOrDefault(emptySet())

    private fun siteExceptionMenuLabel(column: BrowserColumn): String {
        val origin = canonicalOrigin(column.url) ?: return "Site exception unavailable"
        return if (origin in filterExceptions()) "Remove site exception for ${Uri.parse(origin).host}" else "Add site exception for ${Uri.parse(origin).host}"
    }

    private fun toggleSiteException(column: BrowserColumn) {
        val origin = canonicalOrigin(column.url) ?: return showMessage("Open an HTTP or HTTPS page first.")
        val exceptions = filterExceptions().toMutableSet()
        if (!exceptions.add(origin)) exceptions.remove(origin)
        preferences().edit().putString(KEY_FILTER_EXCEPTIONS, JSONArray(exceptions.sorted()).toString()).apply()
        showMessage(if (origin in exceptions) "Filtering paused for this site." else "Filtering restored for this site.")
    }

    private fun filterPolicyTitle(policy: String) = when (policy) {
        FILTER_FORCE_ENABLED -> "On for this column"
        FILTER_FORCE_DISABLED -> "Off for this column"
        else -> "Follow global settings"
    }

    private fun chooseFilterPolicy(column: BrowserColumn) {
        val choices = arrayOf("Follow global settings", "Always on", "Always off")
        val selected = listOf(FILTER_INHERIT, FILTER_FORCE_ENABLED, FILTER_FORCE_DISABLED).indexOf(column.filterPolicy).coerceAtLeast(0)
        dialogBuilder().setTitle("Column filtering")
            .setSingleChoiceItems(choices, selected) { dialog, which ->
                column.filterPolicy = listOf(FILTER_INHERIT, FILTER_FORCE_ENABLED, FILTER_FORCE_DISABLED)[which]
                saveWorkspace()
                column.webView?.let { view -> view.url?.let { applyCosmeticFilters(column, view, it) } }
                dialog.dismiss()
            }.setNegativeButton("Cancel", null).show()
    }

    private fun showWorkspacePicker() {
        val popup = newPopup(if (isTabletWidth()) workspaceButton else phoneColumnMenuButton)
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
        val phone = !isTabletWidth()
        val popup = newPopup(if (phone) phoneColumnMenuButton else column.menuButton)
        val index = columns.indexOf(column)
        popup.menu.setGroupDividerEnabled(true)
        if (phone) {
            popup.menu.add(Menu.NONE, MENU_BACK, 0, "Back").isEnabled = column.webView?.canGoBack() == true
            popup.menu.add(Menu.NONE, MENU_FORWARD, 1, "Forward").isEnabled = column.webView?.canGoForward() == true
        }
        popup.menu.add(Menu.NONE, MENU_EDIT_COLUMN, 0, "Edit column…")
        popup.menu.add(Menu.NONE, MENU_DUPLICATE_COLUMN, 1, "Duplicate column")
        popup.menu.add(Menu.NONE, MENU_MOVE_COLUMN_LEFT, 2, "Move left").isEnabled = index > 0
        popup.menu.add(Menu.NONE, MENU_MOVE_COLUMN_RIGHT, 3, "Move right").isEnabled = index in 0 until columns.lastIndex
        popup.menu.add(Menu.NONE, MENU_OPEN_URL, 4, "Open website…")
        if (!phone) {
            popup.menu.add(Menu.NONE, MENU_BACK, 5, "Back").isEnabled = column.webView?.canGoBack() == true
            popup.menu.add(Menu.NONE, MENU_FORWARD, 6, "Forward").isEnabled = column.webView?.canGoForward() == true
        }
        popup.menu.add(Menu.NONE, MENU_RELOAD, 7, "Reload")
        popup.menu.add(Menu.NONE, MENU_PROFILE, 8, "Profile: ${profileName(column.profileId)}")
        if (isTabletWidth()) popup.menu.add(Menu.NONE, MENU_COLUMN_WIDTH, 9, "Column width…")
        popup.menu.add(Menu.NONE, MENU_FILTER_POLICY, 10, "Filtering: ${filterPolicyTitle(column.filterPolicy)}")
        popup.menu.add(Menu.NONE, MENU_SITE_EXCEPTION, 11, siteExceptionMenuLabel(column))
        if (activeRewind?.column === column) popup.menu.add(Menu.NONE, MENU_REWIND_CANCEL, 12, "Cancel Rewind")
        else popup.menu.add(Menu.NONE, MENU_REWIND, 12, "Feed Rewind…").isEnabled = column.webView != null && activeRewind == null
        popup.menu.add(Menu.NONE, MENU_CLOSE_COLUMN, 13, "Remove column").isEnabled = columns.size > 1
        popup.menu.add(Menu.NONE, 0, 14, "────────  Workspace  ────────").isEnabled = false
        popup.menu.add(Menu.NONE, MENU_PHONE_WORKSPACE_PICKER, 15, "Switch workspace…")
        popup.menu.add(Menu.NONE, MENU_NEW_WORKSPACE, 16, "New workspace…")
        popup.menu.add(Menu.NONE, MENU_RENAME_WORKSPACE, 17, "Rename workspace…")
        popup.menu.add(Menu.NONE, MENU_DELETE_WORKSPACE, 18, "Delete workspace…").isEnabled = workspaces.size > 1
        popup.menu.add(Menu.NONE, 0, 19, "────────  Application  ────────").isEnabled = false
        popup.menu.add(Menu.NONE, MENU_ADD_COLUMN, 20, "Add column")
        popup.menu.add(Menu.NONE, MENU_FILTER_SETTINGS, 21, "Ad & tracker blocking…")
        popup.menu.add(Menu.NONE, MENU_NEW_PROFILE, 22, "Create browser profile")
        popup.menu.add(Menu.NONE, MENU_APPEARANCE, 23, "Appearance…")
        if (phone) {
            popup.menu.add(Menu.NONE, MENU_VIEWPORT_DIAGNOSTICS, 24,
                if (viewportDiagnosticsEnabled) "Stop viewport diagnostics" else "Start viewport diagnostics")
            popup.menu.add(Menu.NONE, MENU_COPY_VIEWPORT_DIAGNOSTICS, 25, "Copy viewport diagnostic report")
                .isEnabled = viewportDiagnostics.isNotEmpty()
        }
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
                MENU_FILTER_POLICY -> chooseFilterPolicy(column)
                MENU_SITE_EXCEPTION -> toggleSiteException(column)
                MENU_REWIND -> chooseRewindIntensity(column)
                MENU_REWIND_CANCEL -> cancelRewind("cancelled")
                MENU_CLOSE_COLUMN -> closeColumn(column)
                MENU_PHONE_WORKSPACE_PICKER -> showWorkspacePicker()
                MENU_ADD_COLUMN -> addColumn()
                MENU_NEW_WORKSPACE -> promptNewWorkspace()
                MENU_RENAME_WORKSPACE -> promptRenameWorkspace()
                MENU_DELETE_WORKSPACE -> confirmDeleteWorkspace()
                MENU_FILTER_SETTINGS -> showFilterSettings()
                MENU_NEW_PROFILE -> promptCreateProfile()
                MENU_APPEARANCE -> showAppearanceSettings()
                MENU_VIEWPORT_DIAGNOSTICS -> setViewportDiagnosticsEnabled(!viewportDiagnosticsEnabled)
                MENU_COPY_VIEWPORT_DIAGNOSTICS -> copyViewportDiagnosticReport()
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
        val index = columns.indexOf(source)
        if (index < 0) return
        val displayTitle = source.customTitle.ifBlank { "Column ${index + 1}" }
        addColumn(ColumnSpec(
            url = source.webView?.url?.takeUnless { it == "about:blank" } ?: source.url,
            widthDp = source.preferredWidthDp,
            profileId = source.profileId,
            title = "$displayTitle copy",
            filterPolicy = source.filterPolicy,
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
        activeColumnId = columns.getOrNull(activeColumnIndex)?.id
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
        cancelRewindForColumn(column, "profile changed")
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
        cancelRewind("workspace changed")
        saveWorkspace()
        columns.forEach { destroyWebView(it.webView) }
        columns.clear()
        columnContainer.removeAllViews()
        activeWorkspaceId = id
        activeColumnIndex = currentWorkspace.activeColumn.coerceAtLeast(0)
        currentWorkspace.columns.ifEmpty { mutableListOf(ColumnSpec()) }.forEach { addColumn(it, scrollTo = false) }
        activeColumnIndex = activeColumnIndex.coerceIn(0, columns.lastIndex)
        activeColumnId = columns[activeColumnIndex].id
        updateLabels()
        saveWorkspaces()
        root.post { updateAdaptiveLayout(scrollToActive = true) }
    }

    private fun closeColumn(column: BrowserColumn) {
        if (columns.size <= 1) return
        val index = columns.indexOf(column)
        if (index < 0) return
        cancelRewindForColumn(column, "column removed")
        destroyWebView(column.webView)
        columnContainer.removeView(column.card)
        columns.removeAt(index)
        if (activeColumnIndex >= columns.size) activeColumnIndex = columns.lastIndex
        else if (index < activeColumnIndex) activeColumnIndex--
        activeColumnId = columns.getOrNull(activeColumnIndex)?.id
        columns.forEachIndexed { newIndex, item -> updateColumnHeader(item, newIndex) }
        saveWorkspace()
        updateLabels()
        updateAdaptiveLayout(scrollToActive = true)
    }

    private fun selectColumn(index: Int) {
        if (columns.isEmpty()) return
        setActiveColumn(columns[index.coerceIn(0, columns.lastIndex)], "explicit navigation")
        updateLabels()
        scrollToColumn(columns[activeColumnIndex])
        saveWorkspace()
    }

    private fun activateColumn(column: BrowserColumn) {
        val index = columns.indexOf(column)
        if (index < 0) return
        setActiveColumn(column, "webview touch down")
        column.webView?.scrollY?.let { column.lastScrollY = it }
        scrollDistancePx = 0
        scrollDirection = 0
        updateLabels()
    }

    private fun setActiveColumn(column: BrowserColumn, reason: String) {
        val index = columns.indexOf(column)
        if (index < 0) return
        val previous = activeColumnId
        activeColumnIndex = index
        activeColumnId = column.id
        if (previous != column.id) {
            recordViewportDiagnostic("selection $previous -> ${column.id}; reason=$reason; viewport=${horizontalScroll.scrollX}; source=user")
        }
        if (previous != column.id && isDebugBuild()) {
            android.util.Log.d("PolydeckGesture", "selection $previous -> ${column.id}; reason=$reason; source=user")
        }
    }

    private fun isDebugBuild() = applicationInfo.flags and android.content.pm.ApplicationInfo.FLAG_DEBUGGABLE != 0

    private fun isTabletWidth(): Boolean = lastWindowWidthDp >= TABLET_WIDTH_DP

    private fun updateAdaptiveLayout(scrollToActive: Boolean = false) {
        if (!::root.isInitialized || columns.isEmpty()) return
        activeColumnId?.let { id ->
            val stableIndex = columns.indexOfFirst { it.id == id }
            if (stableIndex >= 0) activeColumnIndex = stableIndex
        }
        val availableWidthDp = ((root.width - root.paddingLeft - root.paddingRight) / resources.displayMetrics.density).toInt().coerceAtLeast(1)
        val phoneWidth = availableWidthDp < TABLET_WIDTH_DP
        horizontalScroll.phonePageMode = phoneWidth
        if (isDebugBuild()) {
            android.util.Log.d(
                "PolydeckViewport",
                "layout widthDp=$availableWidthDp phone=$phoneWidth selected=$activeColumnId " +
                    "viewport=${horizontalScroll.scrollX} scrollToActive=$scrollToActive",
            )
        }
        recordViewportDiagnostic("layout widthDp=$availableWidthDp phone=$phoneWidth selected=$activeColumnId viewport=${horizontalScroll.scrollX} scrollToActive=$scrollToActive")
        if (!phoneWidth) setPhoneNavigationVisible(true, immediate = true)
        brandWordmark.visibility = if (phoneWidth) View.GONE else View.VISIBLE
        brandContainer.layoutParams = (brandContainer.layoutParams as LinearLayout.LayoutParams).apply {
            width = if (phoneWidth) dp(30) else ViewGroup.LayoutParams.WRAP_CONTENT
        }
        topBar.visibility = if (!phoneWidth) View.VISIBLE else View.GONE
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
        if (activeRewind?.column === column) {
            column.lastScrollY = scrollY
            return
        }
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

    private fun startRewind(column: BrowserColumn, screens: Int) {
        val webView = column.webView ?: return
        if (activeRewind != null || screens !in REWIND_SCREEN_LEVELS) return
        revealNavigationForInteraction()
        val overlay = FrameLayout(this).apply {
            setBackgroundColor(Color.argb(166, 0, 0, 0))
            isClickable = true
            isFocusable = true
            contentDescription = "Feed Rewind progress"
        }
        val panel = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            setPadding(dp(22), dp(18), dp(22), dp(18))
        }
        val row = LinearLayout(this).apply { gravity = Gravity.CENTER; orientation = LinearLayout.HORIZONTAL }
        val clock = TextView(this).apply {
            text = "◴"
            textSize = 34f
            setTextColor(Color.WHITE)
            gravity = Gravity.CENTER
            contentDescription = "Rewind animation"
        }
        val intensity = REWIND_SCREEN_LEVELS.indexOf(screens).let { listOf("Soft", "Medium", "Strong", "Extreme")[it] }
        val status = TextView(this).apply {
            text = "Rewinding · $intensity"
            textSize = 16f
            setTextColor(Color.WHITE)
            setPadding(dp(12), 0, 0, 0)
        }
        row.addView(clock, LinearLayout.LayoutParams(dp(44), dp(48)))
        row.addView(status)
        val cancel = TextView(this).apply {
            text = "Cancel"
            textSize = 14f
            gravity = Gravity.CENTER
            setTextColor(Color.WHITE)
            background = rounded(Color.argb(65, 255, 255, 255), dp(8), Color.argb(130, 255, 255, 255))
            minHeight = dp(48)
            minWidth = dp(88)
            setPadding(dp(14), 0, dp(14), 0)
            setOnClickListener { cancelRewind("cancelled") }
        }
        panel.addView(row, LinearLayout.LayoutParams(-2, -2))
        panel.addView(cancel, LinearLayout.LayoutParams(-2, dp(48)).apply { gravity = Gravity.CENTER; topMargin = dp(12) })
        overlay.addView(panel, FrameLayout.LayoutParams(-2, -2, Gravity.CENTER))
        val animator = ValueAnimator.ofFloat(0f, 360f).apply {
            duration = REWIND_CLOCK_ROTATION_MS
            repeatCount = ValueAnimator.INFINITE
            addUpdateListener { clock.rotation = -(it.animatedValue as Float) }
        }
        val operation = RewindOperation(column, overlay, clock, animator, screens)
        activeRewind = operation
        column.frame.addView(overlay, FrameLayout.LayoutParams(-1, -1))
        animator.start()
        operation.lastScrollY = webView.scrollY
        operation.startedAt = SystemClock.uptimeMillis()
        operation.runner = Runnable { continueRewind(operation) }
        rewindHandler.postDelayed(operation.runner!!, REWIND_START_DELAY_MS)
    }

    private fun chooseRewindIntensity(column: BrowserColumn) {
        if (column.webView == null || activeRewind != null) return
        val levels = arrayOf("Soft — 5 screens", "Medium — 15 screens", "Strong — 30 screens", "Extreme — 60 screens")
        dialogBuilder().setTitle("Feed Rewind")
            .setItems(levels) { _, index -> startRewind(column, REWIND_SCREEN_LEVELS[index]) }
            .setNegativeButton("Cancel", null)
            .show()
    }

    private fun continueRewind(operation: RewindOperation) {
        if (activeRewind !== operation) return
        val webView = operation.column.webView
        if (webView == null || columns.none { it === operation.column } || webView.parent !== operation.column.frame) {
            cancelRewind("column unavailable")
            return
        }
        if (SystemClock.uptimeMillis() - operation.startedAt >= REWIND_MAX_DURATION_MS || operation.steps >= operation.maxScreens) {
            cancelRewind("complete", notify = true)
            return
        }
        val distance = (webView.height * REWIND_STEP_RATIO).toInt().coerceAtLeast(dp(160))
        operation.scrollAnimator?.cancel()
        operation.scrollAnimator = ValueAnimator.ofInt(webView.scrollY, webView.scrollY + distance).apply {
            duration = REWIND_STEP_DELAY_MS - 40
            addUpdateListener { webView.scrollTo(0, it.animatedValue as Int) }
            start()
        }
        operation.steps++
        val runner = operation.runner ?: return
        rewindHandler.postDelayed(runner, REWIND_STEP_DELAY_MS)
        webView.postDelayed({
            if (activeRewind !== operation) return@postDelayed
            if (webView.scrollY <= operation.lastScrollY) operation.stalledChecks++ else operation.stalledChecks = 0
            operation.lastScrollY = webView.scrollY
            val atEnd = !webView.canScrollVertically(1)
            if (atEnd && operation.stalledChecks >= REWIND_END_STALL_LIMIT) {
                rewindHandler.removeCallbacks(runner)
                rewindHandler.postDelayed({
                    if (activeRewind !== operation) return@postDelayed
                    if (webView.canScrollVertically(1)) {
                        operation.stalledChecks = 0
                        continueRewind(operation)
                    } else {
                        cancelRewind("complete", notify = true)
                    }
                }, REWIND_DYNAMIC_WAIT_MS)
            }
        }, REWIND_PROGRESS_CHECK_MS)
    }

    private fun cancelRewind(reason: String, notify: Boolean = false) {
        val operation = activeRewind ?: return
        activeRewind = null
        operation.runner?.let(rewindHandler::removeCallbacks)
        operation.animator.cancel()
        operation.scrollAnimator?.cancel()
        operation.column.frame.removeView(operation.overlay)
        if (!isTabletWidth()) setPhoneNavigationVisible(true)
        if (notify && reason == "complete") showMessage("Feed Rewind complete.")
    }

    private fun cancelRewindForColumn(column: BrowserColumn, reason: String) {
        if (activeRewind?.column === column) cancelRewind(reason)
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
        val targetHeight = if (visible) fullColumnHeight else 0

        if (!immediate && visible == phoneNavigationVisible && currentHeight == targetHeight) return
        val previousVisibility = phoneNavigationVisible
        phoneNavigationVisible = visible
        scrollDistancePx = 0
        scrollDirection = 0
        suppressScrollUntil = SystemClock.uptimeMillis() + PHONE_SCROLL_SETTLE_MS

        if (visible) {
            topBar.visibility = View.GONE
            phoneColumnBar.visibility = View.VISIBLE
        }
        if (isDebugBuild() && previousVisibility != visible) {
            android.util.Log.d("PolydeckGesture", "toolbar visible=$visible; selected=${activeColumnId}; viewport=${horizontalScroll.scrollX}; source=programmatic")
        }
        if (previousVisibility != visible) {
            recordViewportDiagnostic("toolbar visible=$visible selected=$activeColumnId viewport=${horizontalScroll.scrollX} source=programmatic")
        }
        if (immediate) {
            setBarHeights(0, if (visible) fullColumnHeight else 0)
            finishNavigationAnimation(visible)
            return
        }

        val startTop = 0
        val startColumn = if (currentHeight == 0 && visible) 0 else phoneColumnBar.layoutParams.height.coerceAtLeast(0)
        val endTop = 0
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
        setBarHeights(0, if (visible) dp(PHONE_COLUMN_BAR_HEIGHT) else 0)
        topBar.visibility = View.GONE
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
            if (isDebugBuild()) android.util.Log.d("PolydeckGesture", "viewport target=${column.id}; current=${horizontalScroll.scrollX}; source=programmatic")
            horizontalScroll.scrollToPage(column.card.left, column.id, smooth)
        }
    }

    private fun applyTheme() {
        val wasDark = palette.dark
        val dark = effectiveDarkMode()
        setTheme(activityThemeResource(dark))
        palette = if (dark) Palette.dark() else Palette.light()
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
            it.webView?.let { webView ->
                applyWebViewAppearance(webView)
                if (palette.dark != wasDark) {
                    webView.setBackgroundColor(palette.surface)
                    webView.postInvalidateOnAnimation()
                }
            }
        }
    }

    private fun effectiveDarkMode(): Boolean = when (themeChoice) {
        THEME_LIGHT -> false
        THEME_DARK -> true
        else -> resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
    }

    private fun activityThemeResource(dark: Boolean): Int =
        if (dark) R.style.PolydeckActivityThemeDark else R.style.PolydeckActivityThemeLight

    private fun algorithmicDarkeningSupported(): Boolean =
        WebViewFeature.isFeatureSupported(WebViewFeature.ALGORITHMIC_DARKENING)

    private fun applyWebViewAppearance(webView: WebView) {
        if (!algorithmicDarkeningSupported()) return
        runCatching {
            WebSettingsCompat.setAlgorithmicDarkeningAllowed(
                webView.settings,
                palette.dark && preferences().getBoolean(KEY_DARKEN_WEBSITE_CONTENT, true),
            )
        }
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
    private fun dp(value: Int): Int = (value * resources.displayMetrics.density).toInt()
    private fun showMessage(message: String) = Toast.makeText(this, message, Toast.LENGTH_SHORT).show()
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
        var filterPolicy: String = FILTER_INHERIT,
        var id: String = UUID.randomUUID().toString(),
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
        @Volatile var url: String = "",
        @Volatile var filterPolicy: String = FILTER_INHERIT,
        var webView: WebView? = null,
        var lastScrollY: Int = 0,
        val id: String = UUID.randomUUID().toString(),
    )
    private data class RewindOperation(
        val column: BrowserColumn,
        val overlay: View,
        val clock: View,
        val animator: ValueAnimator,
        val maxScreens: Int,
        var scrollAnimator: ValueAnimator? = null,
        var steps: Int = 0,
        var stalledChecks: Int = 0,
        var lastScrollY: Int = 0,
        var startedAt: Long = 0L,
        var runner: Runnable? = null,
    )

    companion object {
        private const val PREFS = "polydeck_android"
        private const val KEY_COLUMNS = "columns"
        private const val KEY_PROFILES = "profiles"
        private const val KEY_WORKSPACES = "workspaces_v1"
        private const val KEY_ACTIVE_WORKSPACE = "active_workspace"
        private const val KEY_THEME = "theme"
        private const val KEY_DARKEN_WEBSITE_CONTENT = "darken_website_content"
        private const val KEY_BLOCK_ADS = "filter_block_ads"
        private const val KEY_BLOCK_TRACKERS = "filter_block_trackers"
        private const val KEY_AUTO_UPDATE_FILTERS = "filter_auto_update"
        private const val KEY_FILTER_EXCEPTIONS = "filter_site_exceptions"
        private const val KEY_FILTER_UPDATED_AT = "filter_updated_at"
        private const val KEY_FILTER_VERSION = "filter_version"
        private const val KEY_FILTER_UPDATE_NOTE = "filter_update_note"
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
        private const val THEME_SYSTEM = "system"
        private const val THEME_LIGHT = "light"
        private const val THEME_DARK = "dark"
        private const val WORKSPACE_MENU_BASE = 1000
        private const val COLUMN_MENU_BASE = 2000
        private const val MENU_ADD_COLUMN = 10
        private const val MENU_NEW_WORKSPACE = 11
        private const val MENU_RENAME_WORKSPACE = 12
        private const val MENU_NEW_PROFILE = 13
        private const val MENU_APPEARANCE = 14
        private const val MENU_DELETE_WORKSPACE = 17
        private const val MENU_OPEN_URL = 20
        private const val MENU_BACK = 21
        private const val MENU_FORWARD = 22
        private const val MENU_PHONE_WORKSPACE_PICKER = 39
        private const val MENU_RELOAD = 23
        private const val MENU_PROFILE = 24
        private const val MENU_COLUMN_WIDTH = 25
        private const val MENU_CLOSE_COLUMN = 26
        private const val MENU_EDIT_COLUMN = 27
        private const val MENU_DUPLICATE_COLUMN = 28
        private const val MENU_MOVE_COLUMN_LEFT = 29
        private const val MENU_MOVE_COLUMN_RIGHT = 30
        private const val MENU_FILTER_SETTINGS = 31
        private const val MENU_FILTER_POLICY = 32
        private const val MENU_SITE_EXCEPTION = 33
        private const val MENU_REWIND = 34
        private const val MENU_REWIND_CANCEL = 38
        private const val MENU_VIEWPORT_DIAGNOSTICS = 39
        private const val MENU_COPY_VIEWPORT_DIAGNOSTICS = 40
        private const val MAX_VIEWPORT_DIAGNOSTICS = 400
        private const val FILTER_INHERIT = "inherit"
        private const val FILTER_FORCE_ENABLED = "enabled"
        private const val FILTER_FORCE_DISABLED = "disabled"
        private const val FILTER_UPDATE_INTERVAL_MS = 24L * 60 * 60 * 1000
        private const val MAX_FILTER_LIST_BYTES = 8 * 1024 * 1024
        private const val EASYLIST_URL = "https://easylist.to/easylist/easylist.txt"
        private const val EASYPRIVACY_URL = "https://easylist.to/easylist/easyprivacy.txt"
        private const val REWIND_START_DELAY_MS = 240L
        private const val REWIND_STEP_DELAY_MS = 240L
        private const val REWIND_PROGRESS_CHECK_MS = 280L
        private const val REWIND_DYNAMIC_WAIT_MS = 900L
        private const val REWIND_MAX_DURATION_MS = 35_000L
        private const val REWIND_CLOCK_ROTATION_MS = 900L
        private const val REWIND_END_STALL_LIMIT = 2
        private const val REWIND_STEP_RATIO = 0.72f
        private val REWIND_SCREEN_LEVELS = intArrayOf(5, 15, 30, 60)
    }

    private class ColumnScrollView(context: Context) : HorizontalScrollView(context) {
        var phonePageMode = false
        var onViewportDiagnostic: ((String) -> Unit)? = null
        var onViewportChanged: ((x: Int, oldX: Int, expected: Boolean) -> Unit)? = null
        private var expectedPageX: Int? = null
        private var expectedPageId: String? = null

        fun scrollToPage(x: Int, columnId: String, smooth: Boolean) {
            expectedPageX = x
            expectedPageId = columnId
            onViewportDiagnostic?.invoke("explicit viewport request target=$columnId x=$x current=$scrollX smooth=$smooth")
            if (smooth) super.smoothScrollTo(x, 0) else super.scrollTo(x, 0)
            if (scrollX == x) clearExpectedPage()
        }

        override fun scrollTo(x: Int, y: Int) {
            if (phonePageMode && expectedPageX == null && x != scrollX) {
                onViewportDiagnostic?.invoke("blocked non-explicit scroll x=$scrollX->$x target=$expectedPageId")
                return
            }
            super.scrollTo(x, y)
        }

        override fun onScrollChanged(l: Int, t: Int, oldl: Int, oldt: Int) {
            val expected = expectedPageX
            val isExpected = expected != null
            super.onScrollChanged(l, t, oldl, oldt)
            onViewportChanged?.invoke(l, oldl, isExpected)
            if (expected != null && l == expected) clearExpectedPage()
        }

        override fun requestChildFocus(child: View, focused: View) {
            if (phonePageMode) onViewportDiagnostic?.invoke("native child-focus request viewport=$scrollX")
            super.requestChildFocus(child, focused)
        }

        override fun requestChildRectangleOnScreen(child: View, rectangle: Rect, immediate: Boolean): Boolean {
            if (phonePageMode) {
                onViewportDiagnostic?.invoke("blocked native child-rectangle reveal viewport=$scrollX")
                return false
            }
            return super.requestChildRectangleOnScreen(child, rectangle, immediate)
        }

        override fun computeScrollDeltaToGetChildRectOnScreen(rect: Rect): Int {
            if (phonePageMode) {
                onViewportDiagnostic?.invoke("blocked focus visibility scroll viewport=$scrollX")
                return 0
            }
            return super.computeScrollDeltaToGetChildRectOnScreen(rect)
        }

        override fun onInterceptTouchEvent(ev: android.view.MotionEvent): Boolean {
            if (phonePageMode) return false
            if (ev.action == android.view.MotionEvent.ACTION_DOWN) {
                val child = getChildAt(0) ?: return false
                val localY = ev.y
                if (localY > child.context.resources.displayMetrics.density * COLUMN_HEADER_HEIGHT) return false
            }
            return super.onInterceptTouchEvent(ev)
        }

        private fun clearExpectedPage() {
            expectedPageX = null
            expectedPageId = null
        }

        companion object { private const val COLUMN_HEADER_HEIGHT = 38 }
    }
}
