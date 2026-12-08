#pragma once

#include <windows.h>

#include <string>

// 文件不存在是空记录，其他打开或读取错误必须让导出失败。
inline bool readDevlogFile(const std::wstring &path, std::string &contents) {
    HANDLE file = CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                              nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr);
    if (file == INVALID_HANDLE_VALUE) {
        const DWORD error = GetLastError();
        return error == ERROR_FILE_NOT_FOUND || error == ERROR_PATH_NOT_FOUND;
    }
    char buffer[16384];
    DWORD count = 0;
    bool ok = true;
    std::string text;
    while (true) {
        if (!ReadFile(file, buffer, sizeof buffer, &count, nullptr)) {
            ok = false;
            break;
        }
        if (count == 0) {
            break;
        }
        text.append(buffer, count);
    }
    CloseHandle(file);
    if (ok) {
        if (text.size() >= 3 && text.compare(0, 3, "\xEF\xBB\xBF") == 0) {
            text.erase(0, 3);
        }
        contents += text;
    }
    return ok;
}
