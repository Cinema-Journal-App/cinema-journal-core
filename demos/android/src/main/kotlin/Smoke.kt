package app.yingjian.demo

import app.yingjian.core.*
import com.sun.net.httpserver.HttpServer
import java.net.InetSocketAddress
import java.nio.file.Files
import java.util.concurrent.atomic.AtomicReference
import org.json.JSONObject

fun main() {
    val merged = checkCore(Files.createTempDirectory("yingjian-smoke").toFile())
    checkDav(merged)
    println("Kotlin/JVM OK — crypto, merge, backup, stats, local store, OkHttp WebDAV, cancellation")
}

private fun checkDav(local: String) {
    val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
    val upload = AtomicReference<String>()
    server.createContext("/movie-tracker/") { exchange ->
        val stored = upload.get()
        if (exchange.requestMethod == "GET" && stored != null) {
            val body = stored.toByteArray()
            exchange.responseHeaders.add("ETag", "\"v1\"")
            exchange.responseHeaders.add("ETag", "\"v2\"")
            exchange.sendResponseHeaders(200, body.size.toLong())
            exchange.responseBody.use { it.write(body) }
            return@createContext
        }
        val status = when (exchange.requestMethod) {
            "MKCOL" -> 405
            "GET" -> 404
            "PUT" -> if (exchange.requestHeaders.getFirst("If-None-Match") == "*") {
                upload.set(exchange.requestBody.bufferedReader().use { it.readText() })
                201
            } else 412
            else -> 400
        }
        exchange.sendResponseHeaders(status, -1)
        exchange.close()
    }
    server.start()
    try {
        val config = JSONObject().put("url", "http://127.0.0.1:" + server.address.port)
            .put("username", "test").put("password", "test").put("passphrase", passphrase)
        val http = OkHttpTransport()
        var cancelled = true
        val check = object : CancelCheck {
            override fun shouldCancel(): Boolean = cancelled
        }
        val aborted = runCatching { webdavSync(config.toString(), local, http, check) }.exceptionOrNull()
        check((aborted as CoreException.Failure).reason == "Cancelled" && upload.get() == null)
        cancelled = false
        val synced = webdavSync(config.toString(), local, http, check)
        check(!JSONObject(synced).has("apiKeys") && decryptText(upload.get(), passphrase) == synced)
        config.put("syncAPIKeys", true)
        val blocked = runCatching { webdavSync(config.toString(), local, http, check) }.exceptionOrNull()
        check((blocked as CoreException.Failure).reason == "MissingVersion")
    } finally {
        server.stop(0)
    }
}
