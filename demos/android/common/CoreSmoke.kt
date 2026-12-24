package app.yingjian.demo

import app.yingjian.core.*
import java.io.File
import org.json.JSONObject

private const val sample = """{"schema":3,"records":[{"id":"a","title":"影见🎬","cinema":"万达影城","date":"2026.12.17","year":2026,"price":45,"updatedAt":11}]}"""
internal const val passphrase = "共享口令-é"

fun checkCore(directory: File): String {
    val local = seedApiKeys(sample, "tmdb-demo", "omdb-demo")
    val encrypted = encryptText(local, passphrase)
    check(decryptText(encrypted, passphrase) == local)
    val bad = runCatching { decryptText(encrypted, "wrong") }.exceptionOrNull()
    check((bad as CoreException.Failure).reason == "DecryptFailed")
    val merged = mergeSyncPayloads(sample.replace("影见🎬", "旧标题").replace("11}", "8}"), local)
    val rows = JSONObject(merged).getJSONArray("records")
    check(rows.length() == 1 && rows.getJSONObject(0).getString("title") == "影见🎬")

    val backup = exportFullBackup(merged, """{"tmdbKey":"tmdb-demo","omdbKey":"omdb-demo"}""")
    check(!JSONObject(backup).has("apiKeys"))
    val parsed = JSONObject(parseImport(backup, "json"))
    check(parsed.getBoolean("isFullBackup"))
    check(parsed.getJSONObject("settings").getString("omdbKey") == "omdb-demo")
    val stats = JSONObject(computeStats(parsed.getJSONArray("records").toString(), 2026))
    check(stats.getInt("totalScreenings") == 1)
    check(stats.getJSONArray("spending").getJSONObject(0).getDouble("total") == 45.0)

    val config = """{"url":"https://dav.example","username":"a","password":"secret","passphrase":"demo","syncAPIKeys":true}"""
    val switched = applySyncConfig(merged, config, config.replace("\"a\"", "\"b\""), "current", "")
    val result = JSONObject(switched)
    check(result.getBoolean("accountChanged") && result.getBoolean("invalidateSync"))
    val keys = result.getJSONObject("payload").getJSONObject("apiKeys")
    check(keys.getJSONObject("tmdb").getString("value") == "current" && !keys.has("omdb"))

    val tmdb = object : HttpTransport {
        override fun send(request: String): String {
            check(JSONObject(request).getString("url").contains("search/movie?api_key=test"))
            val data = """{"results":[{"id":7,"title":"影见","poster_path":"/7.jpg"}]}"""
            return JSONObject().put("status", 200).put("body", data).toString()
        }
    }
    val film = serviceRequest("""{"action":"search","key":"test","title":"影见"}""", tmdb)
    check(JSONObject(film).getJSONObject("best").getInt("id") == 7)
    directory.mkdirs()
    try {
        localStoreSave(directory.path, merged)
        val disk = directory.resolve("snapshot.json").readText()
        check(!disk.contains("tmdb-demo") && !disk.contains("omdb-demo"))
        check(localStoreLoad(directory.path, true, "tmdb-demo", "omdb-demo") == merged)
    } finally {
        directory.deleteRecursively()
    }
    return merged
}
