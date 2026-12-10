#pragma once

#include <windows.h>

#include <functional>
#include <optional>
#include <string>
#include <vector>

#include "../common/gui_font.h"

namespace wowtype::tsf {

class FloatingStatusBar {
public:
    static constexpr UINT brandButton = 100;

    struct Action {
        UINT id;
        std::wstring text;
        std::wstring label;
        wchar_t glyph = L'\0';
    };

    FloatingStatusBar() = default;
    ~FloatingStatusBar();
    FloatingStatusBar(const FloatingStatusBar &) = delete;
    FloatingStatusBar &operator=(const FloatingStatusBar &) = delete;

    void update(HWND target, const std::vector<Action> &actions, bool compact, bool hideFullscreen, bool dark,
                COLORREF accent);
    void hide();
    static bool hasSavedPosition();
    static void resetPosition();

    std::function<void(UINT)> invoke;
    std::function<void(POINT)> openMenu;
    std::function<void()> appearanceChanged;

private:
    bool create(HWND target);
    void layout(UINT dpi);
    void place();
    void readSavedPosition();
    void refreshVisibility();
    void hideWindow();
    void drawButton(const DRAWITEMSTRUCT &item);
    LRESULT handle(UINT message, WPARAM wParam, LPARAM lParam);
    static LRESULT CALLBACK windowProc(HWND, UINT, WPARAM, LPARAM);
    static LRESULT CALLBACK buttonProc(HWND, UINT, WPARAM, LPARAM, UINT_PTR, DWORD_PTR);

    HWND hwnd_ = nullptr;
    HWND target_ = nullptr;
    HMONITOR targetMonitor_ = nullptr;
    HWND tooltip_ = nullptr;
    PrivateGuiFont textFont_;
    HFONT font_ = nullptr;
    HFONT symbolFont_ = nullptr;
    HANDLE symbolResource_ = nullptr;
    HICON logo_ = nullptr;
    std::vector<Action> actions_;
    std::vector<HWND> buttons_;
    std::optional<POINT> position_;
    POINT dragOffset_{};
    POINT dragStart_{};
    bool dragging_ = false;
    bool dark_ = false;
    bool compact_ = false;
    bool hideFullscreen_ = true;
    COLORREF accent_ = RGB(0, 95, 57);
    UINT dpi_ = 96;
    int width_ = 0;
    int height_ = 0;
};

} // namespace wowtype::tsf
