plugins {
    id("com.android.application")
}

android {
    namespace = "app.yingjian.demo"
    compileSdk = 36
    defaultConfig {
        applicationId = "app.yingjian.core.smoke"
        minSdk = 24
        targetSdk = 36
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
    }
}

androidComponents.onVariants {
    it.sources.kotlin?.addStaticSourceDirectory("../common")
}

dependencies {
    implementation(project(":bindings"))
    implementation("com.squareup.okhttp3:okhttp:4.12.0")
}
