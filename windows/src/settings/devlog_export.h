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
    void reset(HANDLE handle) {
        close();
        handle_ = handle;
    }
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

inline bool devlogMissing(DWORD error) {
    return error == ERROR_FILE_NOT_FOUND || error == ERROR_PATH_NOT_FOUND;
}

inline HANDLE openDevlogSource(const std::wstring &name) {
    return CreateFileW(name.c_str(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                       nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr);
}

inline DWORD devlogSourceMatches(const std::wstring &name, HANDLE original, bool &same) {
    DevlogHandle observed(openDevlogSource(name));
    if (observed.get() == INVALID_HANDLE_VALUE) {
        const DWORD error = GetLastError();
        same = original == INVALID_HANDLE_VALUE;
        return devlogMissing(error) ? ERROR_SUCCESS : error;
    }
    if (original == INVALID_HANDLE_VALUE) {
        same = false;
        return ERROR_SUCCESS;
    }
    return devlogSameFile(original, observed.get(), same) ? ERROR_SUCCESS : GetLastError();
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
    DevlogHandle oldFile, currentFile;
    bool stable = false;
    for (int attempt = 0; attempt < 3 && !stable; ++attempt) {
        if (cancel && cancel->load()) return {DevlogExportStatus::Cancelled, 0};
        for (const auto &source : {std::pair<const std::wstring &, DevlogHandle &>{oldPath, oldFile},
                                   std::pair<const std::wstring &, DevlogHandle &>{path, currentFile}}) {
            HANDLE handle = openDevlogSource(source.first);
            if (handle == INVALID_HANDLE_VALUE) {
                const DWORD error = GetLastError();
                if (!devlogMissing(error)) return failure(error);
            }
            source.second.reset(handle);
        }
        // 首次轮转也会改变旧日志槽位的存在状态。先确认两份句柄都仍指向对应槽位。
        bool oldMatches = false, currentMatches = false;
        DWORD error = devlogSourceMatches(oldPath, oldFile.get(), oldMatches);
        if (error != ERROR_SUCCESS) return failure(error);
        error = devlogSourceMatches(path, currentFile.get(), currentMatches);
        if (error != ERROR_SUCCESS) return failure(error);
        stable = oldMatches && currentMatches;
    }
    if (!stable) return {};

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
        if (!devlogMissing(error)) return failure(error);
    }
    target.close();

    // 按打开时的大小取得本地快照。Windows 不能替换仍有打开句柄的旧日志，
    // 因此在打开导出目标之前释放两份日志，慢盘不会延长轮转受阻时间。
    constexpr unsigned long long maxSnapshotBytes = 64ull * 1024 * 1024;
    if (static_cast<unsigned long long>(oldSize.QuadPart)
            + static_cast<unsigned long long>(currentSize.QuadPart) > maxSnapshotBytes) return {};
    std::string snapshot;
    snapshot.reserve(static_cast<size_t>(oldSize.QuadPart + currentSize.QuadPart));
    for (const auto &source : {std::pair<HANDLE, LARGE_INTEGER>{oldFile.get(), oldSize},
                               std::pair<HANDLE, LARGE_INTEGER>{currentFile.get(), currentSize}}) {
        if (source.first == INVALID_HANDLE_VALUE) continue;
        const auto begin = snapshot.size();
        snapshot.resize(begin + static_cast<size_t>(source.second.QuadPart));
        for (size_t offset = begin; offset < snapshot.size();) {
            if (cancel && cancel->load()) return {DevlogExportStatus::Cancelled, 0};
            DWORD read = 0;
            const DWORD requested = static_cast<DWORD>(std::min<size_t>(snapshot.size() - offset, 16384));
            if (!ReadFile(source.first, snapshot.data() + offset, requested, &read, nullptr)) return failure(GetLastError());
            if (read == 0) return {};
            offset += read;
        }
        if (snapshot.compare(begin, 3, "\xEF\xBB\xBF") == 0) snapshot.erase(begin, 3);
    }
    oldFile.close();
    currentFile.close();
    if (snapshot.empty()) return {DevlogExportStatus::Empty, 0};
    const size_t lines = std::count(snapshot.begin(), snapshot.end(), '\n');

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
        output = CreateFileW(temporary.c_str(), GENERIC_WRITE | DELETE | FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE,
                             &security, CREATE_NEW,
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
    DWORD volumeFlags = 0;
    bool ok = GetVolumeInformationByHandleW(out.get(), nullptr, 0, nullptr, nullptr, &volumeFlags, nullptr, 0)
        && (volumeFlags & FILE_PERSISTENT_ACLS);
    bool cancelled = false;
    for (size_t offset = 0; ok && offset < snapshot.size();) {
        if (cancel && cancel->load()) { ok = false; cancelled = true; break; }
        DWORD written = 0;
        const DWORD requested = static_cast<DWORD>(std::min<size_t>(snapshot.size() - offset, 16384));
        const BOOL wrote = WriteFile(out.get(), snapshot.data() + offset, requested, &written, nullptr);
        if (!wrote || written == 0) {
            cancelled = !wrote && GetLastError() == ERROR_OPERATION_ABORTED && cancel && cancel->load();
            ok = false;
            break;
        }
        offset += written;
    }
    if (ok && cancel && cancel->load()) { ok = false; cancelled = true; }
    if (ok && !FlushFileBuffers(out.get())) {
        cancelled = GetLastError() == ERROR_OPERATION_ABORTED && cancel && cancel->load();
        ok = false;
    }
    if (ok && cancel && cancel->load()) { ok = false; cancelled = true; }
    if (ok) {
        FILE_DISPOSITION_INFO disposition{};
        disposition.DeleteFile = FALSE;
        if (!SetFileInformationByHandle(out.get(), FileDispositionInfo, &disposition, sizeof disposition)) {
            cancelled = GetLastError() == ERROR_OPERATION_ABORTED && cancel && cancel->load();
            ok = false;
        }
    }
    out.close();
    if (ok && cancel && cancel->load()) { ok = false; cancelled = true; }
    if (ok) {
        if (!MoveFileExW(temporary.c_str(), destination.c_str(), MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)) {
            cancelled = GetLastError() == ERROR_OPERATION_ABORTED && cancel && cancel->load();
            ok = false;
        }
    }
    if (!ok && !DeleteFileW(temporary.c_str())) {
        const DWORD error = GetLastError();
        if (error != ERROR_FILE_NOT_FOUND && error != ERROR_PATH_NOT_FOUND) return {};
    }
    if (!ok) return {cancelled ? DevlogExportStatus::Cancelled : DevlogExportStatus::Error, 0};
    return {DevlogExportStatus::Success, lines};
}
