#pragma once

#include <windows.h>
#include <bcrypt.h>

#include <algorithm>
#include <atomic>
#include <filesystem>
#include <string>
#include <vector>
#include <utility>

// 使用句柄标识源文件，允许输入法在导出期间轮转日志。
class DevlogHandle {
public:
    explicit DevlogHandle(HANDLE handle = INVALID_HANDLE_VALUE) : handle_(handle) {}
    ~DevlogHandle() { close(); }
    DevlogHandle(const DevlogHandle &) = delete;
    DevlogHandle &operator=(const DevlogHandle &) = delete;
    HANDLE get() const { return handle_; }
    void close() {
        if (handle_ != INVALID_HANDLE_VALUE) {
            CloseHandle(handle_);
            handle_ = INVALID_HANDLE_VALUE;
        }
    }
private:
    HANDLE handle_;
};

enum class DevlogExportStatus { Success, Empty, Error, SourceDestination, Cancelled };
struct DevlogExportResult {
    DevlogExportStatus status = DevlogExportStatus::Error;
    size_t lines = 0;
};

inline bool devlogSameFile(HANDLE first, HANDLE second, bool &same) {
    BY_HANDLE_FILE_INFORMATION a{}, b{};
    if (!GetFileInformationByHandle(first, &a) || !GetFileInformationByHandle(second, &b)) {
        return false;
    }
    same = a.dwVolumeSerialNumber == b.dwVolumeSerialNumber && a.nFileIndexHigh == b.nFileIndexHigh &&
           a.nFileIndexLow == b.nFileIndexLow;
    return true;
}

// 文件暂时不存在时也要拒绝其路径，包括通过目录链接到同一父目录的别名。
inline bool devlogSamePath(const std::wstring &first, const std::wstring &second, bool &same) {
    auto absolute = [](const std::wstring &path) -> std::filesystem::path {
        DWORD size = GetFullPathNameW(path.c_str(), 0, nullptr, nullptr);
        if (!size) return {};
        std::wstring buffer(size, L'\0');
        DWORD length = GetFullPathNameW(path.c_str(), size, buffer.data(), nullptr);
        if (!length || length >= size) return {};
        buffer.resize(length);
        return std::filesystem::path(buffer);
    };
    const auto a = absolute(first);
    const auto b = absolute(second);
    if (a.empty() || b.empty()) return false;
    if (CompareStringOrdinal(a.filename().c_str(), -1, b.filename().c_str(), -1, TRUE) != CSTR_EQUAL) {
        same = false;
        return true;
    }
    auto openParent = [](const std::filesystem::path &path) {
        return CreateFileW(path.parent_path().c_str(), FILE_READ_ATTRIBUTES,
                           FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, nullptr,
                           OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, nullptr);
    };
    DevlogHandle firstParent(openParent(a));
    DevlogHandle secondParent(openParent(b));
    if (firstParent.get() == INVALID_HANDLE_VALUE || secondParent.get() == INVALID_HANDLE_VALUE) return false;
    return devlogSameFile(firstParent.get(), secondParent.get(), same);
}

inline DevlogExportResult exportDevlogFiles(const std::wstring &path, const std::wstring &destination,
                                          const std::atomic<bool> *cancel = nullptr) {
    if (cancel && cancel->load()) return {DevlogExportStatus::Cancelled, 0};
    auto failure = [cancel](DWORD error) -> DevlogExportResult {
        if (error == ERROR_OPERATION_ABORTED && cancel && cancel->load()) {
            return {DevlogExportStatus::Cancelled, 0};
        }
        return {};
    };
    const std::wstring oldPath = path + L".1";
    for (const auto &source : {path, oldPath}) {
        bool same = false;
        if (!devlogSamePath(source, destination, same)) return failure(GetLastError());
        if (same) return {DevlogExportStatus::SourceDestination, 0};
    }
    auto openSource = [](const std::wstring &name) {
        return CreateFileW(name.c_str(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                           nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr);
    };
    DevlogHandle oldFile(openSource(oldPath));
    DWORD oldError = oldFile.get() == INVALID_HANDLE_VALUE ? GetLastError() : ERROR_SUCCESS;
    DevlogHandle currentFile(openSource(path));
    DWORD currentError = currentFile.get() == INVALID_HANDLE_VALUE ? GetLastError() : ERROR_SUCCESS;
    auto missing = [](DWORD error) { return error == ERROR_FILE_NOT_FOUND || error == ERROR_PATH_NOT_FOUND; };
    if ((oldError != ERROR_SUCCESS && !missing(oldError)) ||
        (currentError != ERROR_SUCCESS && !missing(currentError))) {
        return failure(oldError != ERROR_SUCCESS && !missing(oldError) ? oldError : currentError);
    }

    LARGE_INTEGER oldSize{}, currentSize{};
    if ((oldFile.get() != INVALID_HANDLE_VALUE &&
         (!GetFileSizeEx(oldFile.get(), &oldSize) || oldSize.QuadPart < 0)) ||
        (currentFile.get() != INVALID_HANDLE_VALUE &&
         (!GetFileSizeEx(currentFile.get(), &currentSize) || currentSize.QuadPart < 0))) return {};

    // 已存在的目标需比较文件标识，覆盖硬链接或路径别名会破坏原始记录。
    DevlogHandle target(CreateFileW(destination.c_str(), FILE_READ_ATTRIBUTES,
                                    FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                                    nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr));
    if (target.get() != INVALID_HANDLE_VALUE) {
        for (HANDLE source : {oldFile.get(), currentFile.get()}) {
            if (source == INVALID_HANDLE_VALUE) continue;
            bool same = false;
            if (!devlogSameFile(source, target.get(), same)) return {};
            if (same) return {DevlogExportStatus::SourceDestination, 0};
        }
    } else {
        const DWORD error = GetLastError();
        if (!missing(error)) return failure(error);
    }
    target.close();

    // 导出记录包含明文，禁止继承目标目录对其他账户开放的权限。
    HANDLE rawToken = nullptr;
    if (!OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &rawToken)) return {};
    DevlogHandle token(rawToken);
    DWORD tokenSize = 0;
    GetTokenInformation(token.get(), TokenUser, nullptr, 0, &tokenSize);
    if (GetLastError() != ERROR_INSUFFICIENT_BUFFER || !tokenSize) return {};
    std::vector<BYTE> tokenData(tokenSize);
    if (!GetTokenInformation(token.get(), TokenUser, tokenData.data(), tokenSize, &tokenSize)) return {};
    PSID user = reinterpret_cast<TOKEN_USER *>(tokenData.data())->User.Sid;
    const DWORD aclSize = sizeof(ACL) + sizeof(ACCESS_ALLOWED_ACE) - sizeof(DWORD) + GetLengthSid(user);
    std::vector<BYTE> aclData(aclSize);
    PACL acl = reinterpret_cast<PACL>(aclData.data());
    SECURITY_DESCRIPTOR descriptor{};
    if (!InitializeAcl(acl, aclSize, ACL_REVISION) ||
        !AddAccessAllowedAce(acl, ACL_REVISION, FILE_ALL_ACCESS, user) ||
        !InitializeSecurityDescriptor(&descriptor, SECURITY_DESCRIPTOR_REVISION) ||
        !SetSecurityDescriptorOwner(&descriptor, user, FALSE) ||
        !SetSecurityDescriptorDacl(&descriptor, TRUE, acl, FALSE) ||
        !SetSecurityDescriptorControl(&descriptor, SE_DACL_PROTECTED, SE_DACL_PROTECTED)) return {};
    SECURITY_ATTRIBUTES security{sizeof security, &descriptor, FALSE};

    std::wstring temporary;
    HANDLE output = INVALID_HANDLE_VALUE;
    for (int attempt = 0; attempt < 16; ++attempt) {
        if (cancel && cancel->load()) return {DevlogExportStatus::Cancelled, 0};
        unsigned long long random = 0;
        if (BCryptGenRandom(nullptr, reinterpret_cast<PUCHAR>(&random), sizeof random,
                            BCRYPT_USE_SYSTEM_PREFERRED_RNG) < 0) return {};
        temporary = (std::filesystem::path(destination).parent_path() /
                     (L".wowtype-" + std::to_wstring(random) + L".tmp")).wstring();
        output = CreateFileW(temporary.c_str(), GENERIC_WRITE | DELETE, FILE_SHARE_DELETE, &security, CREATE_NEW,
                             FILE_ATTRIBUTE_NORMAL, nullptr);
        if (output != INVALID_HANDLE_VALUE) break;
        const DWORD error = GetLastError();
        if (error != ERROR_FILE_EXISTS && error != ERROR_ALREADY_EXISTS) return failure(error);
    }
    if (output == INVALID_HANDLE_VALUE) return {};
    DevlogHandle out(output);
    FILE_DISPOSITION_INFO cleanup{};
    cleanup.DeleteFile = TRUE;
    if (!SetFileInformationByHandle(out.get(), FileDispositionInfo, &cleanup, sizeof cleanup)) {
        const DWORD error = GetLastError();
        out.close();
        if (!DeleteFileW(temporary.c_str())) {
            const DWORD cleanupError = GetLastError();
            if (cleanupError != ERROR_FILE_NOT_FOUND && cleanupError != ERROR_PATH_NOT_FOUND) return {};
        }
        return failure(error);
    }
    size_t lines = 0;
    bool any = false;
    bool ok = true;
    bool cancelled = false;
    char buffer[16384];
    for (const auto &sourceAndSize : {std::pair<HANDLE, LARGE_INTEGER>{oldFile.get(), oldSize},
                                      std::pair<HANDLE, LARGE_INTEGER>{currentFile.get(), currentSize}}) {
        HANDLE source = sourceAndSize.first;
        if (source == INVALID_HANDLE_VALUE) continue;
        auto remaining = static_cast<unsigned long long>(sourceAndSize.second.QuadPart);
        bool firstChunk = true;
        while (remaining > 0) {
            if (cancel && cancel->load()) { ok = false; cancelled = true; break; }
            DWORD count = 0;
            const DWORD requested = static_cast<DWORD>(std::min<unsigned long long>(remaining, sizeof buffer));
            const BOOL read = ReadFile(source, buffer, requested, &count, nullptr);
            if (!read || count == 0) {
                cancelled = !read && GetLastError() == ERROR_OPERATION_ABORTED && cancel && cancel->load();
                ok = false;
                break;
            }
            remaining -= count;
            DWORD offset = firstChunk && count >= 3 &&
                static_cast<unsigned char>(buffer[0]) == 0xef &&
                static_cast<unsigned char>(buffer[1]) == 0xbb &&
                static_cast<unsigned char>(buffer[2]) == 0xbf ? 3 : 0;
            firstChunk = false;
            any = any || count > offset;
            lines += std::count(buffer + offset, buffer + count, '\n');
            while (offset < count) {
                if (cancel && cancel->load()) { ok = false; cancelled = true; break; }
                DWORD written = 0;
                const BOOL wrote = WriteFile(out.get(), buffer + offset, count - offset, &written, nullptr);
                if (!wrote || written == 0) {
                    cancelled = !wrote && GetLastError() == ERROR_OPERATION_ABORTED && cancel && cancel->load();
                    ok = false;
                    break;
                }
                offset += written;
            }
            if (!ok) break;
        }
        if (!ok) break;
    }
    if (ok && cancel && cancel->load()) { ok = false; cancelled = true; }
    if (ok && any && !FlushFileBuffers(out.get())) {
        cancelled = GetLastError() == ERROR_OPERATION_ABORTED && cancel && cancel->load();
        ok = false;
    }
    if (ok && cancel && cancel->load()) { ok = false; cancelled = true; }
    if (ok && any) {
        FILE_DISPOSITION_INFO disposition{};
        disposition.DeleteFile = FALSE;
        if (!SetFileInformationByHandle(out.get(), FileDispositionInfo, &disposition, sizeof disposition)) {
            cancelled = GetLastError() == ERROR_OPERATION_ABORTED && cancel && cancel->load();
            ok = false;
        }
    }
    out.close();
    if (ok && cancel && cancel->load()) { ok = false; cancelled = true; }
    if (ok && any) {
        if (!MoveFileExW(temporary.c_str(), destination.c_str(), MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)) {
            cancelled = GetLastError() == ERROR_OPERATION_ABORTED && cancel && cancel->load();
            ok = false;
        }
    }
    if ((!ok || !any) && !DeleteFileW(temporary.c_str())) {
        const DWORD error = GetLastError();
        if (error != ERROR_FILE_NOT_FOUND && error != ERROR_PATH_NOT_FOUND) return {};
    }
    if (!ok) return {cancelled ? DevlogExportStatus::Cancelled : DevlogExportStatus::Error, 0};
    return {any ? DevlogExportStatus::Success : DevlogExportStatus::Empty, lines};
}
