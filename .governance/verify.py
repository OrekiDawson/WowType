"""从指定提交（默认 HEAD）校验快照完整性。"""
import argparse
import hashlib
import json
import re
import subprocess
from pathlib import Path

仓库目录 = Path(__file__).resolve().parent.parent


def 读取Git(参数):
    try:
        return subprocess.run(['git', '-C', str(仓库目录), *参数],
                              check=True, capture_output=True).stdout
    except (OSError, subprocess.CalledProcessError) as 失败:
        raise SystemExit('FAIL: 无法读取待核验提交或其治理快照') from 失败


解析器 = argparse.ArgumentParser(description=__doc__)
解析器.add_argument('提交', nargs='?', default='HEAD')
修订 = 解析器.parse_args().提交
提交 = 读取Git(['rev-parse', '--verify', '--end-of-options', f'{修订}^{{commit}}']).decode('ascii').strip()
try:
    版本锁 = json.loads(读取Git(['show', f'{提交}:.governance/rules.lock.json']))
except (UnicodeError, ValueError):
    raise SystemExit('FAIL: 提交中的版本锁不是有效的 JSON')
if not isinstance(版本锁, dict):
    raise SystemExit('FAIL: 提交中的版本锁必须是 JSON 对象')
预期摘要 = 版本锁.get('sha256')
if not isinstance(预期摘要, str) or not re.fullmatch(r'[0-9a-f]{64}', 预期摘要):
    raise SystemExit('FAIL: 锁定记录中的快照哈希无效')
快照 = 读取Git(['show', f'{提交}:.governance/user-rules.md'])
实际摘要 = hashlib.sha256(快照).hexdigest()
if 实际摘要 != 预期摘要:
    raise SystemExit(f'FAIL: 快照哈希不匹配（预期 {预期摘要}，实际 {实际摘要}）')
# 生成格式为一级标题、单行版本元数据和二级正文标题。忽略空行。
try:
    快照正文 = 快照.decode('utf-8')
except UnicodeDecodeError:
    raise SystemExit('FAIL: 提交中的快照不是有效的 UTF-8')
非空行 = (行 for 行 in 快照正文.splitlines() if 行.strip())
主标题 = next(非空行, '')
元数据行 = next(非空行, '')
首节标题 = next(非空行, '')
if (not re.fullmatch(r' {0,3}#[ \t]+\S.*', 主标题)
        or not re.fullmatch(r' {0,3}##[ \t]+\S.*', 首节标题)):
    raise SystemExit('FAIL: 快照须在主标题与正文之间仅包含一行版本元数据')
版本声明 = re.fullmatch(r'版本：[ \t]*([^。\s]+)(?:。.*)?[ \t]*', 元数据行)
if 版本声明 is None or 版本声明.group(1) != 版本锁.get('version'):
    raise SystemExit('FAIL: 快照声明的版本与版本锁不一致')
print(f'PASS: 提交 {提交} 的快照 {版本声明.group(1)} 完整性校验通过，实际哈希 {实际摘要}')
print('规则时效须由授权维护者独立核验并绑定已审核摘要。')
