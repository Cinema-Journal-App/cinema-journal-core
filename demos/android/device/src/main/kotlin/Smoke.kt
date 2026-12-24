package app.yingjian.demo

import android.app.Activity
import android.app.Instrumentation
import android.os.Bundle
import app.yingjian.core.CancelCheck
import app.yingjian.core.HttpTransport
import app.yingjian.core.seedApiKeys
import app.yingjian.core.stampChanges
import app.yingjian.core.webdavSync
import org.json.JSONObject

/** am instrument -w -e port <local test server> app.yingjian.core.smoke/app.yingjian.demo.Smoke */
class Smoke : Instrumentation() {
    private lateinit var arguments: Bundle

    override fun onCreate(arguments: Bundle) {
        super.onCreate(arguments)
        this.arguments = arguments
        start()
    }

    override fun onStart() {
        val result = Bundle()
        try {
            val merged = checkCore(targetContext.cacheDir.resolve("yingjian-smoke"))
            val config = JSONObject()
                .put("url", "http://127.0.0.1:" + arguments.getString("port"))
                .put("username", "test").put("password", "test").put("passphrase", passphrase)
            val transport = OkHttpTransport()
            val active = object : CancelCheck {
                override fun shouldCancel(): Boolean = false
            }
            fun sync(local: String) = webdavSync(config.toString(), local, transport, active)
            val first = sync(merged)
            val rows = JSONObject(first).getJSONArray("records").toString().replace("影见🎬", "新片名")
            val updated = sync(stampChanges(first, rows, 1700000000000L))
            val pulled = sync("[]")
            check(pulled == updated && pulled.contains("新片名") && pulled.contains("1700000000000"))

            // 核心按坚果云地址选择条件写入规则，测试请求只发到本机。
            val server = config.getString("url")
            val origin = "https://dav.jianguoyun.com"
            val nutstore = config.put("url", "$origin/dav/").put("syncAPIKeys", true).toString()
            val loopback = object : HttpTransport {
                override fun send(request: String): String {
                    val req = JSONObject(request)
                    val url = req.getString("url")
                    check(url.startsWith("$origin/dav/"))
                    return transport.send(req.put("url", server + url.removePrefix(origin)).toString())
                }
            }
            val keyed = seedApiKeys(pulled, "tmdb-demo", "")
            check(webdavSync(nutstore, keyed, loopback, active) == keyed)
            check(webdavSync(nutstore, "[]", loopback, active) == keyed)
            result.putString("stream", "YJ_SMOKE_OK\n")
            finish(Activity.RESULT_OK, result)
        } catch (failure: Throwable) {
            result.putString("stream", failure.stackTraceToString())
            finish(Activity.RESULT_CANCELED, result)
        }
    }
}
