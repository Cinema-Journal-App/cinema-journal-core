"""在本机 WebDAV 测试服务与鸿蒙模拟器间验证一次创建、条件更新和只读拉取。"""
import json
import os
import subprocess
import sys
import time
from contextlib import contextmanager
from smoke_server import dav_server

bundle = "app.yingjian.core.smoke"
hap = sys.argv[1]


@contextmanager
def emulator():
    serial = os.getenv("OHOS_DEVICE")
    if serial:
        if serial.startswith("127.0.0.1:"):
            subprocess.run(["hdc", "tconn", serial], check=True)
        yield serial
        return
    name = os.getenv("OHOS_EMULATOR")
    devices = json.loads(subprocess.check_output(["devecocli", "emulator", "list", "--format", "json"]))
    phones = [d for d in devices if d["deviceType"] == "phone" and (not name or name == d["name"])]
    if not phones:
        raise SystemExit("请在 DevEco Studio 中配置手机模拟器，或设置 OHOS_DEVICE 指定已连接的模拟器")
    phone = next((d for d in phones if d["status"] == "running"), phones[0])
    if phone["status"] == "running":
        if not phone["serial"]:
            raise SystemExit("请用 OHOS_DEVICE 指定模拟器的 HDC 地址")
        yield phone["serial"]
        return

    port = "15226"
    serial = f"127.0.0.1:{port}"
    # Studio 安装目录移动后，已有模拟器可能无法自行找到 hdc。
    process = subprocess.Popen(["devecocli", "emulator", "start", phone["name"], "--no-window", "--hdcport", port])
    try:
        while process.poll() is None:
            time.sleep(2)
            if serial not in subprocess.check_output(["hdc", "list", "targets"], text=True):
                subprocess.run(["hdc", "tconn", serial], stdout=subprocess.DEVNULL)
        if process.returncode:
            raise SystemExit(process.returncode)
        yield serial
    finally:
        if process.returncode == 0:
            subprocess.run(["devecocli", "emulator", "stop", phone["name"]], check=True)


def hdc(*args):
    return subprocess.check_output(["hdc", "-t", device, *args], text=True).strip()


def app(command, *args):
    subprocess.run(["devecocli", "device", "app", command, "--device", device, *args], check=True)


def wait_for_boot():
    for _ in range(90):
        state = subprocess.run(
            ["hdc", "-t", device, "shell", "param", "get", "bootevent.boot.completed"],
            capture_output=True, text=True,
        )
        if state.stdout.strip() == "true":
            return
        if device.startswith("127.0.0.1:") and device not in subprocess.check_output(["hdc", "list", "targets"], text=True):
            subprocess.run(["hdc", "tconn", device], stdout=subprocess.DEVNULL)
        time.sleep(1)
    raise SystemExit(f"等待 {device} 启动完成超时")


def launch(port):
    app("install", "--replace", hap)
    app("start", "--bundle", bundle, "--ability", "EntryAbility", "--uri", f"http://127.0.0.1:{port}")
    for _ in range(60):
        pid = hdc("shell", "pidof", bundle)
        if pid.isdigit():
            lines = hdc("shell", "hilog", "-x", "-T", "YingjianCore", "-P", pid)
            if "YJ_SMOKE_FAILED" in lines:
                raise SystemExit(lines)
            if "YJ_SMOKE_OK" in lines:
                print(lines)
                return
        time.sleep(0.5)
    raise SystemExit("未收到本次运行的 YJ_SMOKE_OK")


with emulator() as device:
    wait_for_boot()
    with dav_server() as port:
        endpoint = f"tcp:{port}"
        print(hdc("rport", endpoint, endpoint))
        try:
            launch(port)
        finally:
            hdc("fport", "rm", endpoint, endpoint)
print("HarmonyOS OK — crypto, merge, backup, stats, cancellation, RemoteCommunicationKit WebDAV")
