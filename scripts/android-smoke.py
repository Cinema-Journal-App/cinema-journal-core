"""用指定的 Android 模拟器或测试设备运行无界面的 instrumentation。"""
import os
from pathlib import Path
import subprocess
import sys
import time
from contextlib import contextmanager
from smoke_server import dav_server

sdk = Path(os.environ["ANDROID_HOME"])
adb = sdk / "platform-tools/adb"
bundle = "app.yingjian.core.smoke"


@contextmanager
def device():
    avd = os.getenv("ANDROID_AVD")
    if not avd:
        serial = os.environ.get("ANDROID_SERIAL")
        if not serial:
            raise SystemExit("请设置 ANDROID_AVD 或 ANDROID_SERIAL 选择测试设备")
        yield serial
        return

    port = "5582"
    serial = f"emulator-{port}"
    if serial in subprocess.check_output([adb, "devices"], text=True):
        raise SystemExit(f"请用 ANDROID_SERIAL={serial} 选择已启动的模拟器")
    cmd = [sdk / "emulator/emulator", "-avd", avd, "-port", port, "-no-window",
           "-no-snapshot", "-no-audio", "-no-boot-anim", "-gpu", "software"]
    with subprocess.Popen(cmd) as process:
        try:
            for _ in range(150):
                if process.poll() is not None:
                    raise SystemExit(f"{avd} 无法启动")
                booted = subprocess.run([adb, "-s", serial, "shell", "getprop", "sys.boot_completed"],
                                        capture_output=True, text=True)
                if booted.stdout.strip() == "1":
                    break
                time.sleep(1)
            else:
                raise SystemExit(f"等待 {avd} 启动超时")
            yield serial
        finally:
            if process.poll() is None:
                subprocess.run([adb, "-s", serial, "emu", "kill"])
                try:
                    process.wait(timeout=15)
                except subprocess.TimeoutExpired:
                    process.terminate()


def run(serial, *args):
    return subprocess.check_output([adb, "-s", serial, *args], text=True, timeout=120).strip()


with device() as serial, dav_server() as port:
    abi = run(serial, "shell", "getprop", "ro.product.cpu.abi")
    page = run(serial, "shell", "getconf", "PAGE_SIZE")
    print(f"{abi} page size {page}")
    print(run(serial, "install", "-r", sys.argv[1]))
    endpoint = f"tcp:{port}"
    run(serial, "reverse", endpoint, endpoint)
    try:
        output = run(serial, "shell", "am", "instrument", "-w", "-e", "port", str(port),
                     bundle + "/app.yingjian.demo.Smoke")
        if "YJ_SMOKE_OK" not in output:
            raise SystemExit(output)
    finally:
        run(serial, "reverse", "--remove", endpoint)
print("Android OK — crypto, merge, backup, stats, local store, OkHttp WebDAV")
