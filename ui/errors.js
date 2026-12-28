"use strict";
(()=>{
    // Keep failure reports independent of the main bundle and omit messages, data and stack strings.
    function report(kind,filename,line,column){
        window.ipc?.postMessage(JSON.stringify({action:"uiError",seq:0,kind,
            file:filename?.split("/").pop(),line,column}));
    }
    window.addEventListener("error",e=>report(e.error?.name,e.filename,e.lineno,e.colno));
    window.addEventListener("unhandledrejection",()=>report("unhandledrejection"));
})();
