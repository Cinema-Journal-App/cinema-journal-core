plugins {
    id("com.android.library")
}

android {
    namespace = "app.yingjian.core"
    compileSdk = 36
    defaultConfig {
        minSdk = 24
        consumerProguardFiles("consumer-rules.pro")
    }
}

androidComponents.onVariants {
    it.sources.kotlin?.addStaticSourceDirectory("../../../dist/android/kotlin")
    it.sources.jniLibs?.addStaticSourceDirectory("../../../dist/android/jniLibs")
}

dependencies {
    api("net.java.dev.jna:jna:5.17.0@aar")
}
