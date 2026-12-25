# JNA retrouve ces classes par leur nom, depuis le code natif.
-keep class com.sun.jna.** { *; }
-keep class * extends com.sun.jna.** { *; }
-keep interface * extends com.sun.jna.** { *; }
-dontwarn java.awt.**

# La bibliothèque d'appels, elle aussi, appelle ces classes par leur nom.
-keep class org.webrtc.** { *; }
-keep class org.jni_zero.** { *; }
-dontwarn org.webrtc.**
-dontwarn org.jni_zero.**
