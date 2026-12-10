#pragma once

#include <windows.h>
#include <bcrypt.h>

#include <algorithm>
#include <filesystem>
#include <string>
#include <vector>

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

enum class DevlogExportStatus { Success, Empty, Error, SourceDestination };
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
    auto filename = [](const std::filesystem::path &path) {
        auto name = path.filename().wstring();
        while (!name.empty() && (name.back() == L' ' || name.back() == L'.')) name.pop_back();
        return name;
    };
    if (CompareStringOrdinal(filename(a).c_str(), -1, filename(b).c_str(), -1, TRUE) != CSTR_EQUAL) {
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

inline DevlogExportResult exportDevlogFiles(const std::wstring &path, const std::wstring &destination) {
    const std::wstring rotated = path + L".1";
    for (const auto &source : {path, rotated}) {
        bool same = false;
        if (!devlogSamePath(source, destination, same)) return {};
        if (same) return {DevlogExportStatus::SourceDestination, 0};
    }
    // 只有源文件确实不存在时才跳过。读取失败时保留原有导出。
    const auto missing = [](DWORD error) {
        return error == ERROR_FILE_NOT_FOUND || error == ERROR_PATH_NOT_FOUND;
    };
    DevlogHandle target(CreateFileW(destination.c_str(), FILE_READ_ATTRIBUTES,
                                   FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                                   nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr));
    if (target.get() == INVALID_HANDLE_VALUE && !missing(GetLastError())) return {};
    std::string contents;
    for (const auto &source : {rotated, path}) {
        DevlogHandle input(CreateFileW(source.c_str(), GENERIC_READ,
                                      FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                                      nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr));
        if (input.get() == INVALID_HANDLE_VALUE) {
            if (missing(GetLastError())) continue;
            return {};
        }
        if (target.get() != INVALID_HANDLE_VALUE) {
            bool same = false;
            if (!devlogSameFile(input.get(), target.get(), same)) return {};
            if (same) return {DevlogExportStatus::SourceDestination, 0};
        }
        LARGE_INTEGER size{};
        if (!GetFileSizeEx(input.get(), &size) || size.QuadPart < 0 || size.QuadPart > MAXDWORD) return {};
        std::string data(static_cast<size_t>(size.QuadPart), '\0');
        DWORD offset = 0;
        while (offset < data.size()) {
            DWORD count = 0;
            if (!ReadFile(input.get(), data.data() + offset, static_cast<DWORD>(data.size() - offset),
                          &count, nullptr) || count == 0) return {};
            offset += count;
        }
        contents.append(data, data.compare(0, 3, "\xEF\xBB\xBF") == 0 ? 3 : 0);
    }
    target.close();
    if (contents.empty()) return {DevlogExportStatus::Empty, 0};
    if (contents.size() > MAXDWORD) return {};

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
        unsigned long long random = 0;
        if (BCryptGenRandom(nullptr, reinterpret_cast<PUCHAR>(&random), sizeof random,
                            BCRYPT_USE_SYSTEM_PREFERRED_RNG) < 0) return {};
        temporary = (std::filesystem::path(destination).parent_path() /
                     (L".wowtype-" + std::to_wstring(random) + L".tmp")).wstring();
        output = CreateFileW(temporary.c_str(), GENERIC_WRITE | FILE_READ_ATTRIBUTES, 0, &security, CREATE_NEW,
                             FILE_ATTRIBUTE_NORMAL, nullptr);
        if (output != INVALID_HANDLE_VALUE) break;
        const DWORD error = GetLastError();
        if (error != ERROR_FILE_EXISTS && error != ERROR_ALREADY_EXISTS) return {};
    }
    if (output == INVALID_HANDLE_VALUE) return {};
    DevlogHandle out(output);
    DWORD flags = 0;
    DWORD written = 0;
    const bool saved = GetVolumeInformationByHandleW(out.get(), nullptr, 0, nullptr, nullptr, &flags, nullptr, 0)
        && (flags & FILE_PERSISTENT_ACLS)
        && WriteFile(out.get(), contents.data(), static_cast<DWORD>(contents.size()), &written, nullptr)
        && written == contents.size()
        && FlushFileBuffers(out.get());
    out.close();
    if (!saved || !MoveFileExW(temporary.c_str(), destination.c_str(),
                              MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)) {
        DeleteFileW(temporary.c_str());
        return {};
    }
    return {DevlogExportStatus::Success, static_cast<size_t>(std::count(contents.begin(), contents.end(), '\n'))};
}
