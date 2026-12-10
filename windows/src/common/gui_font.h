#pragma once

#include <windows.h>

#include <string>

namespace wowtype {

inline bool usesTraditionalChineseUi() {
    const auto language = GetUserDefaultUILanguage();
    const auto region = SUBLANGID(language);
    return PRIMARYLANGID(language) == LANG_CHINESE &&
           (region == SUBLANG_CHINESE_TRADITIONAL || region == SUBLANG_CHINESE_HONGKONG ||
            region == SUBLANG_CHINESE_MACAU);
}

class PrivateGuiFont {
public:
    PrivateGuiFont() = default;
    PrivateGuiFont(const PrivateGuiFont &) = delete;
    PrivateGuiFont &operator=(const PrivateGuiFont &) = delete;

    ~PrivateGuiFont() {
        if (!path_.empty()) {
            RemoveFontResourceExW(path_.c_str(), FR_PRIVATE, nullptr);
        }
    }

    void load(const std::wstring &installation) {
        if (installation.empty() || !path_.empty()) {
            return;
        }
        const bool traditional = usesTraditionalChineseUi();
        const auto path = installation + L"\\fonts\\private\\" +
            (traditional ? L"MiSans-TC-Variable.ttf" : L"MiSans-Variable.ttf");
        if (AddFontResourceExW(path.c_str(), FR_PRIVATE, nullptr)) {
            path_ = path;
            family_ = traditional ? L"Misans TC VF" : L"MiSans VF";
        }
    }

    const wchar_t *family() const { return family_; }

private:
    std::wstring path_;
    const wchar_t *family_ = L"Microsoft YaHei UI";
};

} // namespace wowtype
