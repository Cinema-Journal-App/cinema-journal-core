package app.yingjian.demo

import app.yingjian.core.CoreException
import app.yingjian.core.HttpTransport
import java.io.IOException
import java.util.concurrent.TimeUnit
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import org.json.JSONObject

/** 从工作线程调用，同一个客户端可用于 WebDAV、影片服务和识票。 */
class OkHttpTransport(private val client: OkHttpClient = OkHttpClient()) : HttpTransport {
    override fun send(request: String): String {
        val input = JSONObject(request)
        val headers = input.getJSONObject("headers")
        val body = if (input.isNull("body")) null else input.getString("body").toRequestBody()
        val builder = Request.Builder().url(input.getString("url"))
        headers.keys().forEach { name -> builder.header(name, headers.getString(name)) }
        val message = builder.method(input.getString("method"), body).build()
        val timeout = input.optLong("timeoutSeconds")
        val http = if (timeout > 0) client.newBuilder()
            .readTimeout(timeout, TimeUnit.SECONDS)
            .callTimeout(timeout, TimeUnit.SECONDS)
            .build() else client
        try {
            return http.newCall(message).execute().use { response ->
                val result = JSONObject()
                val fields = JSONObject()
                response.headers.names().forEach { name ->
                    fields.put(name, response.headers(name).joinToString(", "))
                }
                result.put("status", response.code)
                result.put("headers", fields)
                result.put("body", response.body?.string().orEmpty())
                result.toString()
            }
        } catch (ex: IOException) {
            throw CoreException.Failure(ex.message ?: "HTTP transport error")
        }
    }
}
