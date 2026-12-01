mergeInto(LibraryManager.library, {
    shift_storage_get: function (keyPtr, keyLen, outPtr, capacity) {
        var value = localStorage.getItem(UTF8ToString(keyPtr, keyLen));
        if (value === null) return -1;
        var size = lengthBytesUTF8(value);
        if (size <= capacity) stringToUTF8(value, outPtr, capacity + 1);
        return size;
    },
    shift_storage_set: function (keyPtr, keyLen, valuePtr, valueLen) {
        try {
            localStorage.setItem(UTF8ToString(keyPtr, keyLen), UTF8ToString(valuePtr, valueLen));
            return 0;
        } catch (e) {
            return -1;
        }
    },
});
