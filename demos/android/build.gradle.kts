plugins {
    kotlin("jvm") version "2.4.10"
    id("com.android.application") version "9.4.1" apply false
    id("com.android.library") version "9.4.1" apply false
    application
}

allprojects { repositories { google(); mavenCentral() } }

kotlin {
    jvmToolchain(21)
    sourceSets.main { kotlin.srcDirs("common", "../../dist/android/kotlin") }
}

dependencies {
    implementation("net.java.dev.jna:jna:5.17.0")
    implementation("com.squareup.okhttp3:okhttp:4.12.0")
    implementation("org.json:json:20250517")
}

application {
    mainClass.set("app.yingjian.demo.SmokeKt")
}

tasks.named<JavaExec>("run") {
    systemProperty("jna.library.path", file("../../target/release").absolutePath)
}
