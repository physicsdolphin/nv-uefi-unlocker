import ctypes, time, json, math
from ctypes import wintypes

user32 = ctypes.windll.user32
gdi32 = ctypes.windll.gdi32
opengl32 = ctypes.windll.opengl32

WS_OVERLAPPEDWINDOW = 0x00CF0000
PFD_DRAW_TO_WINDOW = 0x00000004
PFD_SUPPORT_OPENGL = 0x00000020
PFD_DOUBLEBUFFER = 0x00000001
PFD_TYPE_RGBA = 0

GL_VENDOR = 0x1F00
GL_RENDERER = 0x1F01
GL_VERSION = 0x1F02
GL_COLOR_BUFFER_BIT = 0x00004000
GL_DEPTH_BUFFER_BIT = 0x00000100
GL_CULL_FACE = 0x0B44
GL_DEPTH_TEST = 0x0B71
GL_LINE_SMOOTH = 0x0B20
GL_BLEND = 0x0BE2
GL_SRC_ALPHA = 0x0302
GL_ONE_MINUS_SRC_ALPHA = 0x0303
GL_LINE_SMOOTH_HINT = 0x0C52
GL_NICEST = 0x1102
GL_LIGHTING = 0x0B50
GL_LIGHT0 = 0x4000
GL_LIGHT_MODEL_TWO_SIDE = 0x0B52
GL_FRONT_AND_BACK = 0x0408
GL_LINE = 0x1B01
GL_FILL = 0x1B02
GL_LINES = 0x0001
GL_TRIANGLES = 0x0004
GL_FLOAT = 0x1406
GL_VERTEX_ARRAY = 0x8074
GL_NORMAL_ARRAY = 0x8075
GL_FRAMEBUFFER = 0x8D40
GL_RENDERBUFFER = 0x8D41
GL_RGBA8 = 0x8058
GL_DEPTH_COMPONENT24 = 0x81A6
GL_COLOR_ATTACHMENT0 = 0x8CE0
GL_DEPTH_ATTACHMENT = 0x8D00
GL_FRAMEBUFFER_COMPLETE = 0x8CD5
GL_ARRAY_BUFFER = 0x8892
GL_STATIC_DRAW = 0x88E4

class PIXELFORMATDESCRIPTOR(ctypes.Structure):
    _fields_ = [
        ("nSize", wintypes.WORD), ("nVersion", wintypes.WORD), ("dwFlags", wintypes.DWORD),
        ("iPixelType", wintypes.BYTE), ("cColorBits", wintypes.BYTE),
        ("cRedBits", wintypes.BYTE), ("cRedShift", wintypes.BYTE),
        ("cGreenBits", wintypes.BYTE), ("cGreenShift", wintypes.BYTE),
        ("cBlueBits", wintypes.BYTE), ("cBlueShift", wintypes.BYTE),
        ("cAlphaBits", wintypes.BYTE), ("cAlphaShift", wintypes.BYTE),
        ("cAccumBits", wintypes.BYTE), ("cAccumRedBits", wintypes.BYTE),
        ("cAccumGreenBits", wintypes.BYTE), ("cAccumBlueBits", wintypes.BYTE),
        ("cAccumAlphaBits", wintypes.BYTE), ("cDepthBits", wintypes.BYTE),
        ("cStencilBits", wintypes.BYTE), ("cAuxBuffers", wintypes.BYTE),
        ("iLayerType", wintypes.BYTE), ("bReserved", wintypes.BYTE),
        ("dwLayerMask", wintypes.DWORD), ("dwVisibleMask", wintypes.DWORD),
        ("dwDamageMask", wintypes.DWORD),
    ]

WNDPROC = ctypes.WINFUNCTYPE(ctypes.c_ssize_t, wintypes.HWND, wintypes.UINT, ctypes.c_size_t, ctypes.c_ssize_t)
class WNDCLASSW(ctypes.Structure):
    _fields_ = [
        ("style", wintypes.UINT), ("lpfnWndProc", WNDPROC), ("cbClsExtra", ctypes.c_int),
        ("cbWndExtra", ctypes.c_int), ("hInstance", wintypes.HINSTANCE), ("hIcon", wintypes.HANDLE),
        ("hCursor", wintypes.HANDLE), ("hbrBackground", wintypes.HANDLE),
        ("lpszMenuName", wintypes.LPCWSTR), ("lpszClassName", wintypes.LPCWSTR),
    ]

kernel32 = ctypes.windll.kernel32
kernel32.GetModuleHandleW.argtypes = [wintypes.LPCWSTR]; kernel32.GetModuleHandleW.restype = wintypes.HMODULE
user32.DefWindowProcW.argtypes = [wintypes.HWND, wintypes.UINT, ctypes.c_size_t, ctypes.c_ssize_t]
user32.DefWindowProcW.restype = ctypes.c_ssize_t
user32.RegisterClassW.argtypes = [ctypes.POINTER(WNDCLASSW)]; user32.RegisterClassW.restype = wintypes.ATOM
user32.CreateWindowExW.argtypes = [
    wintypes.DWORD, wintypes.LPCWSTR, wintypes.LPCWSTR, wintypes.DWORD,
    ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int,
    wintypes.HWND, wintypes.HMENU, wintypes.HINSTANCE, wintypes.LPVOID
]
user32.CreateWindowExW.restype = wintypes.HWND
user32.GetDC.argtypes = [wintypes.HWND]; user32.GetDC.restype = wintypes.HDC
user32.ReleaseDC.argtypes = [wintypes.HWND, wintypes.HDC]; user32.ReleaseDC.restype = ctypes.c_int
user32.DestroyWindow.argtypes = [wintypes.HWND]; user32.DestroyWindow.restype = wintypes.BOOL
gdi32.ChoosePixelFormat.argtypes = [wintypes.HDC, ctypes.POINTER(PIXELFORMATDESCRIPTOR)]; gdi32.ChoosePixelFormat.restype = ctypes.c_int
gdi32.SetPixelFormat.argtypes = [wintypes.HDC, ctypes.c_int, ctypes.POINTER(PIXELFORMATDESCRIPTOR)]; gdi32.SetPixelFormat.restype = wintypes.BOOL
opengl32.wglCreateContext.argtypes = [wintypes.HDC]; opengl32.wglCreateContext.restype = wintypes.HANDLE
opengl32.wglMakeCurrent.argtypes = [wintypes.HDC, wintypes.HANDLE]; opengl32.wglMakeCurrent.restype = wintypes.BOOL
opengl32.wglDeleteContext.argtypes = [wintypes.HANDLE]; opengl32.wglDeleteContext.restype = wintypes.BOOL
opengl32.wglGetProcAddress.argtypes = [ctypes.c_char_p]; opengl32.wglGetProcAddress.restype = ctypes.c_void_p
opengl32.glGetString.argtypes = [ctypes.c_uint]; opengl32.glGetString.restype = ctypes.c_char_p
opengl32.glViewport.argtypes = [ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int]
opengl32.glLineWidth.argtypes = [ctypes.c_float]
opengl32.glVertexPointer.argtypes = [ctypes.c_int, ctypes.c_uint, ctypes.c_int, ctypes.c_void_p]
opengl32.glNormalPointer.argtypes = [ctypes.c_uint, ctypes.c_int, ctypes.c_void_p]
opengl32.glDrawArrays.argtypes = [ctypes.c_uint, ctypes.c_int, ctypes.c_int]
opengl32.glClear.argtypes = [ctypes.c_uint]
opengl32.glEnable.argtypes = [ctypes.c_uint]; opengl32.glDisable.argtypes = [ctypes.c_uint]
opengl32.glEnableClientState.argtypes = [ctypes.c_uint]
opengl32.glBlendFunc.argtypes = [ctypes.c_uint, ctypes.c_uint]
opengl32.glHint.argtypes = [ctypes.c_uint, ctypes.c_uint]
opengl32.glPolygonMode.argtypes = [ctypes.c_uint, ctypes.c_uint]
opengl32.glLightModeli.argtypes = [ctypes.c_uint, ctypes.c_int]
opengl32.glFinish.argtypes = []

def get_proc(name, restype, argtypes):
    p = opengl32.wglGetProcAddress(name.encode())
    if not p: raise RuntimeError(f"Missing GL proc {name}")
    return ctypes.WINFUNCTYPE(restype, *argtypes)(p)

def run_gl_bench():
    hinst = ctypes.windll.kernel32.GetModuleHandleW(None)
    cls_name = f"NVQuadroFBO_{int(time.time()*1000)}"
    wndproc = WNDPROC(lambda h, m, w, l: user32.DefWindowProcW(h, m, w, l))
    wc = WNDCLASSW(lpfnWndProc=wndproc, hInstance=hinst, lpszClassName=cls_name)
    user32.RegisterClassW(ctypes.byref(wc))
    hwnd = user32.CreateWindowExW(0, cls_name, "GLFBO", WS_OVERLAPPEDWINDOW, 0, 0, 64, 64, None, None, hinst, None)
    hdc = user32.GetDC(hwnd)

    pfd = PIXELFORMATDESCRIPTOR(nSize=ctypes.sizeof(PIXELFORMATDESCRIPTOR), nVersion=1,
        dwFlags=PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER,
        iPixelType=PFD_TYPE_RGBA, cColorBits=32, cDepthBits=24)
    gdi32.SetPixelFormat(hdc, gdi32.ChoosePixelFormat(hdc, ctypes.byref(pfd)), ctypes.byref(pfd))
    hrc = opengl32.wglCreateContext(hdc)
    opengl32.wglMakeCurrent(hdc, hrc)

    # Load FBO & VBO extensions
    glGenFramebuffers = get_proc("glGenFramebuffers", None, [ctypes.c_int, ctypes.POINTER(ctypes.c_uint)])
    glBindFramebuffer = get_proc("glBindFramebuffer", None, [ctypes.c_uint, ctypes.c_uint])
    glGenRenderbuffers = get_proc("glGenRenderbuffers", None, [ctypes.c_int, ctypes.POINTER(ctypes.c_uint)])
    glBindRenderbuffer = get_proc("glBindRenderbuffer", None, [ctypes.c_uint, ctypes.c_uint])
    glRenderbufferStorage = get_proc("glRenderbufferStorage", None, [ctypes.c_uint, ctypes.c_uint, ctypes.c_int, ctypes.c_int])
    glFramebufferRenderbuffer = get_proc("glFramebufferRenderbuffer", None, [ctypes.c_uint, ctypes.c_uint, ctypes.c_uint, ctypes.c_uint])
    glCheckFramebufferStatus = get_proc("glCheckFramebufferStatus", ctypes.c_uint, [ctypes.c_uint])
    glGenBuffers = get_proc("glGenBuffers", None, [ctypes.c_int, ctypes.POINTER(ctypes.c_uint)])
    glBindBuffer = get_proc("glBindBuffer", None, [ctypes.c_uint, ctypes.c_uint])
    glBufferData = get_proc("glBufferData", None, [ctypes.c_uint, ctypes.c_ssize_t, ctypes.c_void_p, ctypes.c_uint])

    W, H = 1920, 1080
    fbo, rb_col, rb_dep = ctypes.c_uint(), ctypes.c_uint(), ctypes.c_uint()
    glGenFramebuffers(1, ctypes.byref(fbo))
    glBindFramebuffer(GL_FRAMEBUFFER, fbo.value)
    glGenRenderbuffers(1, ctypes.byref(rb_col))
    glBindRenderbuffer(GL_RENDERBUFFER, rb_col.value)
    glRenderbufferStorage(GL_RENDERBUFFER, GL_RGBA8, W, H)
    glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_RENDERBUFFER, rb_col.value)
    glGenRenderbuffers(1, ctypes.byref(rb_dep))
    glBindRenderbuffer(GL_RENDERBUFFER, rb_dep.value)
    glRenderbufferStorage(GL_RENDERBUFFER, GL_DEPTH_COMPONENT24, W, H)
    glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_RENDERBUFFER, rb_dep.value)
    if glCheckFramebufferStatus(GL_FRAMEBUFFER) != GL_FRAMEBUFFER_COMPLETE:
        raise RuntimeError("FBO incomplete")

    opengl32.glViewport(0, 0, W, H)
    opengl32.glDisable(GL_CULL_FACE)
    opengl32.glEnable(GL_DEPTH_TEST)

    # Build 1,200,000 non-degenerate small triangles (3.6M verts) & 1,800,000 non-degenerate diagonal lines
    # Use a 200x200 grid repeated across 10 depth layers = 800,000 triangles (2,400,000 vertices)
    gx, gy, layers = 200, 200, 8
    n_tris = gx * gy * 2 * layers  # 640,000 non-degenerate triangles
    n_verts = n_tris * 3           # 1,920,000 vertices
    # Interleaved pos(3f) + norm(3f) = 24 bytes/vert -> ~46 MB VBO on GPU VRAM!
    import array
    buf = array.array('f')
    dx, dy = 1.9 / gx, 1.9 / gy
    for lay in range(layers):
        z = -0.8 + 1.6 * (lay / max(1, layers - 1))
        for iy in range(gy):
            y0 = -0.95 + iy * dy
            y1 = y0 + dy
            for ix in range(gx):
                x0 = -0.95 + ix * dx
                x1 = x0 + dx
                # Alternating front-facing (CCW) and back-facing (CW) triangles to hammer TWOSIDED_LIGHT!
                if ((ix + iy + lay) & 1) == 0:
                    buf.extend((x0,y0,z, 0,0,1,  x1,y0,z, 0,0,1,  x1,y1,z, 0,0,1))
                    buf.extend((x0,y0,z, 0,0,-1, x0,y1,z, 0,0,-1, x1,y1,z, 0,0,-1))
                else:
                    buf.extend((x0,y0,z, 0,0,-1, x1,y1,z, 0,0,-1, x1,y0,z, 0,0,-1))
                    buf.extend((x0,y0,z, 0,0,1,  x1,y1,z, 0,0,1,  x0,y1,z, 0,0,1))

    vbo = ctypes.c_uint()
    glGenBuffers(1, ctypes.byref(vbo))
    glBindBuffer(GL_ARRAY_BUFFER, vbo.value)
    raw_ptr = buf.buffer_info()[0]
    raw_bytes = len(buf) * 4
    glBufferData(GL_ARRAY_BUFFER, raw_bytes, raw_ptr, GL_STATIC_DRAW)

    opengl32.glEnableClientState(GL_VERTEX_ARRAY)
    opengl32.glEnableClientState(GL_NORMAL_ARRAY)
    opengl32.glVertexPointer(3, GL_FLOAT, 24, ctypes.c_void_p(0))
    opengl32.glNormalPointer(GL_FLOAT, 24, ctypes.c_void_p(12))

    def time_pass(draw_mode, warm=5, iters=30):
        for _ in range(warm):
            opengl32.glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT)
            opengl32.glDrawArrays(draw_mode, 0, n_verts)
        opengl32.glFinish()
        t0 = time.perf_counter()
        for _ in range(iters):
            opengl32.glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT)
            opengl32.glDrawArrays(draw_mode, 0, n_verts)
        opengl32.glFinish()
        dt = time.perf_counter() - t0
        return {'fps': round(iters / dt, 1), 'ms_per_frame': round(dt * 1000.0 / iters, 3), 'mprims_per_s': round(((n_verts // (2 if draw_mode==GL_LINES else 3)) * iters / dt) / 1e6, 1)}

    res = {
        'vendor': opengl32.glGetString(GL_VENDOR).decode(),
        'renderer': opengl32.glGetString(GL_RENDERER).decode(),
        'version': opengl32.glGetString(GL_VERSION).decode(),
        'fbo': f'{W}x{H}',
        'tris': n_tris,
    }

    # Baseline: aliased flat triangles (no Quadro gate)
    opengl32.glDisable(GL_LIGHTING); opengl32.glDisable(GL_BLEND); opengl32.glDisable(GL_LINE_SMOOTH)
    opengl32.glPolygonMode(GL_FRONT_AND_BACK, GL_FILL)
    res['baseline_flat_tris'] = time_pass(GL_TRIANGLES)

    # 1. Smooth anti-aliased lines (960k lines/frame -> Quadro SETUP_SMOOTHLINE!)
    opengl32.glEnable(GL_BLEND); opengl32.glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA)
    opengl32.glEnable(GL_LINE_SMOOTH); opengl32.glHint(GL_LINE_SMOOTH_HINT, GL_NICEST)
    opengl32.glLineWidth(1.5)
    res['smooth_lines_960k'] = time_pass(GL_LINES)

    # 2. Wireframe polygon mode (640k wireframe tris -> Quadro SETUP_POLYMODE!)
    opengl32.glDisable(GL_LINE_SMOOTH); opengl32.glDisable(GL_BLEND)
    opengl32.glPolygonMode(GL_FRONT_AND_BACK, GL_LINE)
    res['polymode_wire_640k'] = time_pass(GL_TRIANGLES)

    # 3. Two-sided lit triangles (640k alternating front/back tris -> Quadro SETUP_TWOSIDED_LIGHT!)
    opengl32.glPolygonMode(GL_FRONT_AND_BACK, GL_FILL)
    opengl32.glEnable(GL_LIGHTING); opengl32.glEnable(GL_LIGHT0)
    opengl32.glLightModeli(GL_LIGHT_MODEL_TWO_SIDE, 1)
    res['twosided_lit_640k'] = time_pass(GL_TRIANGLES)

    # 4. Combined CAD: Two-sided lit + Smooth wireframe
    opengl32.glEnable(GL_BLEND); opengl32.glEnable(GL_LINE_SMOOTH)
    opengl32.glPolygonMode(GL_FRONT_AND_BACK, GL_LINE)
    res['cad_twosided_smooth_wire'] = time_pass(GL_TRIANGLES)

    opengl32.wglMakeCurrent(None, None)
    opengl32.wglDeleteContext(hrc)
    user32.ReleaseDC(hwnd, hdc)
    user32.DestroyWindow(hwnd)
    return res

if __name__ == '__main__':
    print(json.dumps(run_gl_bench(), indent=2))
