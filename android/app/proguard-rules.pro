# JNA retrouve ces classes par leur nom, depuis le code natif.
-keep class com.sun.jna.** { *; }
-keep class * extends com.sun.jna.** { *; }
-keep interface * extends com.sun.jna.** { *; }
-dontwarn java.awt.**
