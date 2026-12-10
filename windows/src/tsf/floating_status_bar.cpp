#include "floating_status_bar.h"

#include <commctrl.h>
#include <dwmapi.h>
#include <windowsx.h>

#include <algorithm>
#include <iterator>

#include "globals.h"

namespace wowtype::tsf {
namespace {

constexpr wchar_t kPlacementKey[] = L"Software\\WowType\\FloatingStatusBar";
constexpr wchar_t kWindowClass[] = L"WowType.FloatingStatusBar";
constexpr UINT_PTR kVisibilityTimer = 1;
constexpr WORD kSymbolResource = 102;

// TSF runs inside other apps. Scope DPI awareness to the status bar's Win32 calls.
class ScopedStatusDpi {
public:
    ScopedStatusDpi() : previous_(SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)) {}
    ~ScopedStatusDpi() {
        if (previous_) {
            SetThreadDpiAwarenessContext(previous_);
        }
    }

private:
    DPI_AWARENESS_CONTEXT previous_;
};

bool savePosition(const POINT &position) {
    HKEY key = nullptr;
    if (RegCreateKeyExW(HKEY_CURRENT_USER, kPlacementKey, 0, nullptr, 0, KEY_SET_VALUE, nullptr, &key, nullptr) !=
        ERROR_SUCCESS) {
        return false;
    }
    const bool saved = RegSetValueExW(key, L"Position", 0, REG_BINARY, reinterpret_cast<const BYTE *>(&position),
                                      sizeof position) == ERROR_SUCCESS;
    RegCloseKey(key);
    return saved;
}

std::optional<POINT> loadPosition() {
    POINT position{};
    DWORD size = sizeof position;
    if (RegGetValueW(HKEY_CURRENT_USER, kPlacementKey, L"Position", RRF_RT_REG_BINARY, nullptr, &position, &size)
        == ERROR_SUCCESS && size == sizeof position) {
        return position;
    }
    return std::nullopt;
}

bool fullscreen(HWND target, HMONITOR monitor) {
    MONITORINFO info{sizeof(info)};
    RECT bounds{};
    if (!GetMonitorInfoW(monitor, &info)) {
        return false;
    }
    if (FAILED(DwmGetWindowAttribute(target, DWMWA_EXTENDED_FRAME_BOUNDS, &bounds, sizeof bounds)) &&
        !GetWindowRect(target, &bounds)) {
        return false;
    }
    // 普通最大化窗口即使碰到显示器边缘也不算全屏。
    if (IsZoomed(target) && (GetWindowLongPtrW(target, GWL_STYLE) & WS_CAPTION) != 0) {
        return false;
    }
    const RECT &screen = info.rcMonitor;
    return bounds.left <= screen.left && bounds.top <= screen.top &&
           bounds.right >= screen.right && bounds.bottom >= screen.bottom;
}

} // namespace

FloatingStatusBar::~FloatingStatusBar() {
    if (hwnd_) {
        DestroyWindow(hwnd_);
    }
    if (font_) {
        DeleteObject(font_);
    }
    if (symbolFont_) {
        DeleteObject(symbolFont_);
    }
    if (symbolResource_) {
        RemoveFontMemResourceEx(symbolResource_);
    }
}

bool FloatingStatusBar::create(HWND target) {
    const ScopedStatusDpi dpi;
    WNDCLASSW windowClass{};
    windowClass.hInstance = g_module;
    windowClass.lpfnWndProc = windowProc;
    windowClass.lpszClassName = kWindowClass;
    windowClass.hCursor = LoadCursorW(nullptr, IDC_ARROW);
    if (!RegisterClassW(&windowClass) && GetLastError() != ERROR_CLASS_ALREADY_EXISTS) {
        return false;
    }
    RECT anchor{};
    GetWindowRect(target, &anchor);
    hwnd_ = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST, kWindowClass, L"WowType 输入法状态栏",
                           WS_POPUP | WS_CLIPCHILDREN, anchor.left, anchor.top, 1, 1, nullptr, nullptr,
                           windowClass.hInstance, this);
    if (!hwnd_) {
        return false;
    }
    textFont_.load(moduleDir());
    const int corner = 2; // DWMWCP_ROUND
    DwmSetWindowAttribute(hwnd_, 33 /* DWMWA_WINDOW_CORNER_PREFERENCE */, &corner, sizeof corner);
    logo_ = LoadIconW(windowClass.hInstance, MAKEINTRESOURCEW(101));
    if (HRSRC resource = FindResourceW(g_module, MAKEINTRESOURCEW(kSymbolResource), RT_RCDATA)) {
        if (HGLOBAL bytes = LoadResource(g_module, resource)) {
            DWORD fonts = 0;
            symbolResource_ = AddFontMemResourceEx(LockResource(bytes), SizeofResource(g_module, resource), nullptr, &fonts);
        }
    }
    INITCOMMONCONTROLSEX common{sizeof(common), ICC_WIN95_CLASSES};
    InitCommonControlsEx(&common);
    tooltip_ = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOPMOST, TOOLTIPS_CLASSW, nullptr, WS_POPUP | TTS_NOPREFIX,
                               CW_USEDEFAULT, CW_USEDEFAULT, CW_USEDEFAULT, CW_USEDEFAULT, hwnd_, nullptr, g_module, nullptr);
    return true;
}

void FloatingStatusBar::update(HWND target, const std::vector<Action> &actions, bool compact, bool hideFullscreen,
                               bool dark, COLORREF accent) {
    if (!target) {
        hide();
        return;
    }
    if (!hwnd_ && !create(target)) {
        return;
    }
    const bool targetChanged = target_ != target;
    target_ = target;
    if (targetChanged) {
        position_ = loadPosition();
    }
    const bool densityChanged = compact_ != compact;
    compact_ = compact;
    hideFullscreen_ = hideFullscreen;
    const bool colorsChanged = dark_ != dark || accent_ != accent;
    dark_ = dark;
    accent_ = accent;

    const bool controlsChanged = !std::equal(actions_.begin(), actions_.end(), actions.begin(), actions.end(),
        [](const Action &previous, const Action &next) { return previous.id == next.id; });
    if (controlsChanged) {
        actions_ = actions;
        for (HWND button : buttons_) {
            if (tooltip_ && button) {
                TOOLINFOW tool{sizeof(tool), TTF_IDISHWND, hwnd_, reinterpret_cast<UINT_PTR>(button)};
                SendMessageW(tooltip_, TTM_DELTOOLW, 0, reinterpret_cast<LPARAM>(&tool));
            }
            DestroyWindow(button);
        }
        buttons_.clear();
        for (const auto &action : actions_) {
            HWND button = CreateWindowExW(0, L"BUTTON", action.label.c_str(), WS_CHILD | WS_VISIBLE | BS_OWNERDRAW,
                                          0, 0, 1, 1, hwnd_,
                                          reinterpret_cast<HMENU>(static_cast<UINT_PTR>(action.id)),
                                          g_module, nullptr);
            if (button) {
                SetWindowSubclass(button, buttonProc, 1, 0);
                if (tooltip_) {
                    TOOLINFOW tool{sizeof(tool), TTF_IDISHWND | TTF_SUBCLASS, hwnd_, reinterpret_cast<UINT_PTR>(button)};
                    tool.lpszText = LPSTR_TEXTCALLBACKW;
                    SendMessageW(tooltip_, TTM_ADDTOOLW, 0, reinterpret_cast<LPARAM>(&tool));
                }
            }
            buttons_.push_back(button);
        }
    } else {
        for (std::size_t i = 0; i < actions_.size(); ++i) {
            if (buttons_[i] && (actions_[i].text != actions[i].text || actions_[i].label != actions[i].label)) {
                SetWindowTextW(buttons_[i], actions[i].label.c_str());
                InvalidateRect(buttons_[i], nullptr, FALSE);
            }
        }
        actions_ = actions;
    }
    if (controlsChanged || densityChanged) {
        layout(GetDpiForWindow(hwnd_));
    } else if (targetChanged) {
        place();
    }
    if (colorsChanged) {
        RedrawWindow(hwnd_, nullptr, nullptr, RDW_INVALIDATE | RDW_ALLCHILDREN);
    }
    if (targetChanged) {
        SetTimer(hwnd_, kVisibilityTimer, 500, nullptr);
    }
    refreshVisibility();
}

void FloatingStatusBar::hide() {
    target_ = nullptr;
    targetMonitor_ = nullptr;
    if (hwnd_) {
        KillTimer(hwnd_, kVisibilityTimer);
        hideWindow();
    }
}

void FloatingStatusBar::hideWindow() {
    const HWND captured = GetCapture();
    if (captured && (captured == hwnd_ || IsChild(hwnd_, captured))) {
        ReleaseCapture();
    }
    ShowWindow(hwnd_, SW_HIDE);
}

bool FloatingStatusBar::hasSavedPosition() { return loadPosition().has_value(); }

void FloatingStatusBar::resetPosition() {
    RegDeleteKeyValueW(HKEY_CURRENT_USER, kPlacementKey, L"Position");
}

void FloatingStatusBar::readSavedPosition() {
    if (dragging_) {
        return;
    }
    const auto saved = loadPosition();
    if (saved.has_value() != position_.has_value() ||
        (saved && (saved->x != position_->x || saved->y != position_->y))) {
        position_ = saved;
        place();
    }
}

void FloatingStatusBar::layout(UINT dpi) {
    dpi_ = dpi ? dpi : USER_DEFAULT_SCREEN_DPI;
    HFONT updated = CreateFontW(-MulDiv(14, dpi_, 96), 0, 0, 0, FW_NORMAL, FALSE, FALSE, FALSE,
                                DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY,
                                DEFAULT_PITCH, textFont_.family());
    if (updated) {
        if (font_) {
            DeleteObject(font_);
        }
        font_ = updated;
    }
    if (symbolResource_) {
        HFONT symbolFont = CreateFontW(-MulDiv(19, dpi_, 96), 0, 0, 0, FW_NORMAL, FALSE, FALSE, FALSE,
                                       DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY,
                                       DEFAULT_PITCH, L"Material Symbols Rounded");
        if (symbolFont) {
            if (symbolFont_) {
                DeleteObject(symbolFont_);
            }
            symbolFont_ = symbolFont;
        }
    }
    height_ = MulDiv(compact_ ? 32 : 40, dpi_, 96);
    const int padding = MulDiv(compact_ ? 2 : 4, dpi_, 96);
    int x = MulDiv(15, dpi_, 96);
    for (std::size_t i = 0; i < buttons_.size(); ++i) {
        const int width = MulDiv(actions_[i].id == brandButton ? 34 : (compact_ ? 42 : 48), dpi_, 96);
        if (HWND button = buttons_[i]) {
            SetWindowPos(button, nullptr, x, padding, width, height_ - 2 * padding,
                         SWP_NOZORDER | SWP_NOACTIVATE);
        }
        x += width + padding;
    }
    width_ = x;
    place();
}

void FloatingStatusBar::place() {
    if (!target_ || !hwnd_) {
        return;
    }
    const ScopedStatusDpi dpi;
    targetMonitor_ = MonitorFromWindow(target_, MONITOR_DEFAULTTONEAREST);
    const HMONITOR savedMonitor = position_ ? MonitorFromPoint(*position_, MONITOR_DEFAULTTONULL) : nullptr;
    HMONITOR monitor = savedMonitor;
    POINT cursor{};
    if (dragging_ && GetCursorPos(&cursor)) {
        monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
    }
    if (!monitor) {
        monitor = targetMonitor_;
    }
    MONITORINFO info{sizeof(info)};
    if (!GetMonitorInfoW(monitor, &info)) {
        return;
    }
    const RECT &work = info.rcWork;
    const POINT desired = position_ && (dragging_ || savedMonitor)
        ? *position_ : POINT{work.right - width_ - MulDiv(16, dpi_, 96), work.bottom - height_ - MulDiv(16, dpi_, 96)};
    const int x = std::clamp<int>(desired.x, work.left, std::max<int>(work.left, work.right - width_));
    const int y = std::clamp<int>(desired.y, work.top, std::max<int>(work.top, work.bottom - height_));
    SetWindowPos(hwnd_, nullptr, x, y, width_, height_, SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER);
}

void FloatingStatusBar::refreshVisibility() {
    if (!target_ || GetForegroundWindow() != target_) {
        hide();
        return;
    }
    const ScopedStatusDpi dpi;
    const auto monitor = MonitorFromWindow(target_, MONITOR_DEFAULTTONEAREST);
    if (monitor != targetMonitor_) {
        place();
    }
    const bool visible = !hideFullscreen_ || !fullscreen(target_, monitor);
    if (visible && !IsWindowVisible(hwnd_)) {
        ShowWindow(hwnd_, SW_SHOWNOACTIVATE);
    } else if (!visible && IsWindowVisible(hwnd_)) {
        hideWindow();
    }
}

void FloatingStatusBar::drawButton(const DRAWITEMSTRUCT &item) {
    const bool pressed = (item.itemState & ODS_SELECTED) != 0;
    const COLORREF surface = dark_ ? RGB(34, 40, 37) : RGB(246, 249, 247);
    const COLORREF fill = pressed ? (dark_ ? RGB(66, 79, 71) : RGB(218, 232, 222)) : surface;
    HBRUSH brush = CreateSolidBrush(fill);
    FillRect(item.hDC, &item.rcItem, brush);
    DeleteObject(brush);
    RECT bounds = item.rcItem;
    if (item.CtlID == brandButton && logo_) {
        const int size = MulDiv(20, dpi_, 96);
        DrawIconEx(item.hDC, (bounds.left + bounds.right - size) / 2, (bounds.top + bounds.bottom - size) / 2,
                   logo_, size, size, 0, nullptr, DI_NORMAL);
        return;
    }
    const auto action = std::find_if(actions_.begin(), actions_.end(),
        [&](const Action &entry) { return entry.id == item.CtlID; });
    if (action == actions_.end()) {
        return;
    }
    const bool symbol = action->glyph != L'\0' && symbolFont_ != nullptr;
    HFONT selectedFont = symbol ? symbolFont_ : font_;
    const auto font = selectedFont ? SelectObject(item.hDC, selectedFont) : nullptr;
    SetBkMode(item.hDC, TRANSPARENT);
    SetTextColor(item.hDC, accent_);
    DrawTextW(item.hDC, symbol ? &action->glyph : action->text.c_str(), symbol ? 1 : -1,
              &bounds, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
    if (font) {
        SelectObject(item.hDC, font);
    }
}

LRESULT CALLBACK FloatingStatusBar::buttonProc(HWND hwnd, UINT message, WPARAM wParam, LPARAM lParam,
                                                UINT_PTR id, DWORD_PTR) {
    switch (message) {
    case WM_MOUSEACTIVATE:
        return MA_NOACTIVATE;
    case WM_LBUTTONDOWN:
        SetCapture(hwnd);
        SendMessageW(hwnd, BM_SETSTATE, TRUE, 0);
        return 0;
    case WM_LBUTTONUP:
        if (GetCapture() == hwnd) {
            ReleaseCapture();
            RECT bounds{};
            GetClientRect(hwnd, &bounds);
            if (PtInRect(&bounds, POINT{GET_X_LPARAM(lParam), GET_Y_LPARAM(lParam)})) {
                SendMessageW(GetParent(hwnd), WM_COMMAND, MAKEWPARAM(GetDlgCtrlID(hwnd), BN_CLICKED),
                             reinterpret_cast<LPARAM>(hwnd));
            }
        }
        return 0;
    case WM_CAPTURECHANGED:
        SendMessageW(hwnd, BM_SETSTATE, FALSE, 0);
        return 0;
    case WM_NCDESTROY:
        RemoveWindowSubclass(hwnd, buttonProc, id);
        break;
    }
    return DefSubclassProc(hwnd, message, wParam, lParam);
}

LRESULT CALLBACK FloatingStatusBar::windowProc(HWND hwnd, UINT message, WPARAM wParam, LPARAM lParam) {
    auto *self = reinterpret_cast<FloatingStatusBar *>(GetWindowLongPtrW(hwnd, GWLP_USERDATA));
    if (message == WM_NCCREATE) {
        self = static_cast<FloatingStatusBar *>(reinterpret_cast<const CREATESTRUCTW *>(lParam)->lpCreateParams);
        self->hwnd_ = hwnd;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(self));
    }
    return self ? self->handle(message, wParam, lParam) : DefWindowProcW(hwnd, message, wParam, lParam);
}

LRESULT FloatingStatusBar::handle(UINT message, WPARAM wParam, LPARAM lParam) {
    switch (message) {
    case WM_MOUSEACTIVATE:
        return MA_NOACTIVATE;
    case WM_DRAWITEM:
        drawButton(*reinterpret_cast<const DRAWITEMSTRUCT *>(lParam));
        return TRUE;
    case WM_PAINT: {
        PAINTSTRUCT paint{};
        HDC dc = BeginPaint(hwnd_, &paint);
        const COLORREF surface = dark_ ? RGB(34, 40, 37) : RGB(246, 249, 247);
        HBRUSH brush = CreateSolidBrush(surface);
        FillRect(dc, &paint.rcPaint, brush);
        DeleteObject(brush);
        RECT grip{MulDiv(6, dpi_, 96), MulDiv(10, dpi_, 96), MulDiv(9, dpi_, 96), height_ - MulDiv(10, dpi_, 96)};
        brush = CreateSolidBrush(accent_);
        FillRect(dc, &grip, brush);
        DeleteObject(brush);
        EndPaint(hwnd_, &paint);
        return 0;
    }
    case WM_COMMAND:
        if (target_ && target_ == GetForegroundWindow() && HIWORD(wParam) == BN_CLICKED) {
            const UINT id = LOWORD(wParam);
            if (id == brandButton && openMenu) {
                RECT bounds{};
                GetWindowRect(reinterpret_cast<HWND>(lParam), &bounds);
                openMenu(POINT{bounds.left, bounds.top});
            } else if (invoke) {
                invoke(id);
            }
        }
        return 0;
    case WM_NOTIFY: {
        auto *notice = reinterpret_cast<NMHDR *>(lParam);
        if (notice->hwndFrom == tooltip_ && notice->code == TTN_GETDISPINFOW) {
            auto *info = reinterpret_cast<NMTTDISPINFOW *>(lParam);
            GetWindowTextW(reinterpret_cast<HWND>(notice->idFrom), info->szText,
                           static_cast<int>(std::size(info->szText)));
            info->lpszText = info->szText;
            return 0;
        }
        break;
    }
    case WM_LBUTTONDOWN: {
        if (GET_X_LPARAM(lParam) < MulDiv(15, dpi_, 96)) {
            RECT bounds{};
            if (!GetWindowRect(hwnd_, &bounds)) {
                return 0;
            }
            dragStart_ = {bounds.left, bounds.top};
            dragOffset_ = {GET_X_LPARAM(lParam), GET_Y_LPARAM(lParam)};
            SetCapture(hwnd_);
            dragging_ = GetCapture() == hwnd_;
        }
        return 0;
    }
    case WM_MOUSEMOVE:
        if (dragging_) {
            POINT cursor{};
            if (GetCursorPos(&cursor)) {
                position_ = POINT{cursor.x - dragOffset_.x, cursor.y - dragOffset_.y};
                place();
            }
        }
        return 0;
    case WM_LBUTTONUP:
        if (dragging_) {
            dragging_ = false;
            ReleaseCapture();
            RECT bounds{};
            if (GetWindowRect(hwnd_, &bounds) && (bounds.left != dragStart_.x || bounds.top != dragStart_.y)) {
                position_ = POINT{bounds.left, bounds.top};
                if (!savePosition(*position_)) {
                    readSavedPosition();
                }
            } else {
                readSavedPosition();
            }
        }
        return 0;
    case WM_CAPTURECHANGED:
        if (dragging_) {
            dragging_ = false;
            readSavedPosition();
        }
        return 0;
    case WM_DISPLAYCHANGE:
        place();
        refreshVisibility();
        return 0;
    case WM_SETTINGCHANGE:
    case WM_THEMECHANGED:
        if (target_ && appearanceChanged) {
            appearanceChanged();
        }
        place();
        refreshVisibility();
        return 0;
    case WM_DPICHANGED: {
        const UINT nextDpi = HIWORD(wParam);
        if (nextDpi && nextDpi != dpi_) {
            if (dragging_) {
                dragOffset_.x = MulDiv(dragOffset_.x, nextDpi, dpi_);
                dragOffset_.y = MulDiv(dragOffset_.y, nextDpi, dpi_);
                POINT cursor{};
                if (GetCursorPos(&cursor)) {
                    position_ = POINT{cursor.x - dragOffset_.x, cursor.y - dragOffset_.y};
                }
            }
            layout(nextDpi);
        }
        return 0;
    }
    case WM_TIMER:
        if (wParam == kVisibilityTimer) {
            refreshVisibility();
            if (target_) {
                readSavedPosition();
            }
        }
        return 0;
    case WM_NCDESTROY: {
        HWND destroyed = hwnd_;
        hwnd_ = nullptr;
        SetWindowLongPtrW(destroyed, GWLP_USERDATA, 0);
        return DefWindowProcW(destroyed, message, wParam, lParam);
    }
    }
    return DefWindowProcW(hwnd_, message, wParam, lParam);
}

} // namespace wowtype::tsf
