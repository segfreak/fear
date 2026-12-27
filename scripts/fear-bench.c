/* fear-bench: C89 + POSIX implementation */
#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <unistd.h>

#define VERSION          "0.1.0"
#define INITIAL_CAPACITY 8

typedef struct
{
    char **items;
    size_t count;
    size_t capacity;
} StringList;

typedef struct
{
    char *name;
    char *object;
    char *binary;
} Backend;

typedef enum
{
    STAGE_COMPILATION = 0,
    STAGE_LINKING     = 1,
    STAGE_EXECUTION   = 2
} Stage;

static const char *stage_names[]
    = { "compilation", "linking", "execution" };
static const char   *default_backends[] = { "cranelift", "llvm", "forge" };
static Backend      *backends           = NULL;
static size_t        backend_count      = 0;
static Stage         stages[3]          = { STAGE_EXECUTION };
static size_t        stage_count        = 1;
static StringList    linker_args;
static const char   *fearc               = "fearc";
static const char   *hyperfine           = "hyperfine";
static const char   *linker              = "cc";
static const char   *benchmark           = NULL;
static const char   *backend_opt         = "aggressive";
static const char   *output_dir          = NULL;
static const char   *artifact_dir        = "/tmp";
static unsigned long warmup              = 3;
static unsigned long runs                = 10;
static int           keep_artifacts      = 0;
static int           show_output         = 0;
static int           hyperfine_checked   = 0;
static int           hyperfine_available = 0;
static volatile sig_atomic_t interrupted = 0;

static void
tracing_message (const char *message)
{
    fprintf (stdout, "fear-bench: %s\n", message);
    fflush (stdout);
}

static void
error_message (const char *message)
{ fprintf (stderr, "fear-bench: error: %s\n", message); }

static void
die (const char *message)
{
    error_message (message);
    exit (EXIT_FAILURE);
}

static void
die_errno (const char *message)
{
    fprintf (stderr, "fear-bench: error: %s: %s\n", message,
             strerror (errno));
    exit (EXIT_FAILURE);
}

static void *
xmalloc (size_t size)
{
    void *ptr;
    ptr = malloc (size == 0 ? 1 : size);
    if (ptr == NULL)
        die ("out of memory");
    return ptr;
}

static char *
xstrdup (const char *value)
{
    size_t length;
    char  *copy;
    length = strlen (value);
    copy   = (char *)xmalloc (length + 1);
    memcpy (copy, value, length + 1);
    return copy;
}

static char *
join_path (const char *directory, const char *name)
{
    size_t a;
    size_t b;
    char  *path;
    a    = strlen (directory);
    b    = strlen (name);
    path = (char *)xmalloc (a + b + 2);
    memcpy (path, directory, a);
    path[a] = '/';
    memcpy (path + a + 1, name, b + 1);
    return path;
}

static void
list_init (StringList *list)
{
    list->items    = NULL;
    list->count    = 0;
    list->capacity = 0;
}

static void
list_push (StringList *list, const char *value)
{
    char **items;
    size_t capacity;
    if (list->count == list->capacity)
    {
        capacity
            = list->capacity == 0 ? INITIAL_CAPACITY : list->capacity * 2;
        items = (char **)realloc (list->items, capacity * sizeof (char *));
        if (items == NULL)
            die ("out of memory");
        list->items    = items;
        list->capacity = capacity;
    }
    list->items[list->count++] = xstrdup (value);
}

static void
list_free (StringList *list)
{
    size_t i;
    for (i = 0; i < list->count; ++i)
        free (list->items[i]);
    free (list->items);
    list_init (list);
}

static int
is_regular_file (const char *path)
{
    struct stat st;
    if (stat (path, &st) != 0)
        return 0;
    return S_ISREG (st.st_mode) != 0;
}

static int
is_executable_file (const char *path)
{ return access (path, X_OK) == 0; }

static int
is_directory (const char *path)
{
    struct stat st;
    if (stat (path, &st) != 0)
        return 0;
    return S_ISDIR (st.st_mode) != 0;
}

static void
mkdir_p (const char *path)
{
    char  *copy;
    char  *p;
    size_t length;
    int    saved_errno;

    if (path == NULL || *path == '\0')
        die ("empty directory path");
    copy   = xstrdup (path);
    length = strlen (copy);
    while (length > 1 && copy[length - 1] == '/')
    {
        copy[length - 1] = '\0';
        --length;
    }
    for (p = copy + 1;; ++p)
    {
        if (*p == '/' || *p == '\0')
        {
            char saved;
            saved = *p;
            *p    = '\0';
            if (*copy != '\0' && mkdir (copy, 0755) != 0)
            {
                saved_errno = errno;
                if (saved_errno != EEXIST || !is_directory (copy))
                {
                    errno = saved_errno;
                    free (copy);
                    die_errno ("cannot create directory");
                }
            }
            *p = saved;
            if (saved == '\0')
                break;
        }
    }
    free (copy);
}

static int
parse_positive (const char *text, unsigned long *result)
{
    unsigned long value;
    const char   *p;
    value = 0;
    if (text == NULL || *text == '\0')
        return 0;
    for (p = text; *p != '\0'; ++p)
    {
        if (*p < '0' || *p > '9')
            return 0;
        if (value > 100000000UL)
            return 0;
        value = value * 10UL + (unsigned long)(*p - '0');
    }
    if (value == 0 || value > 100000000UL)
        return 0;
    *result = value;
    return 1;
}

static int
backend_index (const char *name)
{
    int i;
    for (i = 0; i < 3; ++i)
    {
        if (strcmp (name, default_backends[i]) == 0)
            return i;
    }
    return -1;
}

static void
parse_backends (const char *value)
{
    char    *copy;
    char    *start;
    char    *comma;
    size_t   count;
    size_t   i;
    Backend *new_backends;

    copy  = xstrdup (value);
    count = 0;
    start = copy;
    for (;;)
    {
        comma = strchr (start, ',');
        if (comma != NULL)
            *comma = '\0';
        if (*start == '\0' || backend_index (start) < 0)
            die ("invalid or unsupported backend");
        ++count;
        if (comma == NULL)
            break;
        start = comma + 1;
    }
    new_backends = (Backend *)xmalloc (count * sizeof (Backend));
    start        = copy;
    i            = 0;
    for (;;)
    {
        comma = strchr (start, ',');
        if (comma != NULL)
            *comma = '\0';
        {
            size_t j;
            for (j = 0; j < i; ++j)
            {
                if (strcmp (new_backends[j].name, start) == 0)
                    die ("duplicate backend");
            }
        }
        new_backends[i].name   = xstrdup (start);
        new_backends[i].object = NULL;
        new_backends[i].binary = NULL;
        ++i;
        if (comma == NULL)
            break;
        start = comma + 1;
    }
    free (copy);
    if (backends != NULL)
    {
        for (i = 0; i < backend_count; ++i)
            free (backends[i].name);
        free (backends);
    }
    backends      = new_backends;
    backend_count = count;
}

static void
parse_stages (const char *value)
{
    char  *copy;
    char  *start;
    char  *comma;
    Stage  stage;
    size_t i;

    if (strcmp (value, "all") == 0)
    {
        stages[0]   = STAGE_COMPILATION;
        stages[1]   = STAGE_LINKING;
        stages[2]   = STAGE_EXECUTION;
        stage_count = 3;
        return;
    }
    copy        = xstrdup (value);
    stage_count = 0;
    start       = copy;
    for (;;)
    {
        comma = strchr (start, ',');
        if (comma != NULL)
            *comma = '\0';
        if (strcmp (start, "compilation") == 0)
            stage = STAGE_COMPILATION;
        else if (strcmp (start, "linking") == 0)
            stage = STAGE_LINKING;
        else if (strcmp (start, "execution") == 0)
            stage = STAGE_EXECUTION;
        else
            die ("unsupported stage");
        for (i = 0; i < stage_count; ++i)
        {
            if (stages[i] == stage)
                die ("duplicate stage");
        }
        if (stage_count >= 3)
            die ("too many stages");
        stages[stage_count++] = stage;
        if (comma == NULL)
            break;
        start = comma + 1;
    }
    free (copy);
    if (stage_count == 0)
        die ("no stages specified");
}

static void
usage (void)
{
    printf ("fear-bench %s\n\n", VERSION);
    printf ("Usage: fear-bench [OPTIONS] <benchmark>\n\n");
    printf ("  -b, --backends LIST       cranelift,llvm,forge\n");
    printf ("  -s, --stages LIST         compilation,linking,execution or "
            "all (default: execution)\n");
    printf ("  -lLIB, -LPATH             Link libraries and add library "
            "search paths\n");
    printf ("  -l LIB, -L PATH           Separated forms of -l and -L\n");
    printf ("      -Wl,OPTIONS           Pass options to the linker\n");
    printf ("  -O, --backend-opt LEVEL   Backend optimization level\n");
    printf ("  -w, --warmup COUNT        Hyperfine warmup count\n");
    printf ("  -r, --runs COUNT          Hyperfine run count\n");
    printf ("  -o, --output DIR          Results directory\n");
    printf ("      --artifact-dir DIR    Artifact directory\n");
    printf ("      --linker PATH         Linker command\n");
    printf (
        "      --linker-arg ARG      Pass an arbitrary linker argument\n");
    printf ("      --keep-artifacts      Keep generated artifacts\n");
    printf ("      --show-output         Show benchmark output\n");
    printf ("      --fearc PATH          fearc executable\n");
    printf ("      --hyperfine PATH      hyperfine executable\n");
    printf ("  -h, --help                Show help\n");
    printf ("  -V, --version             Show version\n");
}

static const char *
next_argument (int argc, char **argv, int *index)
{
    if (*index + 1 >= argc)
        die ("missing option argument");
    ++*index;
    return argv[*index];
}

static void
parse_arguments (int argc, char **argv)
{
    int           i;
    const char   *arg;
    unsigned long number;
    i = 1;
    while (i < argc)
    {
        arg = argv[i];
        if (strcmp (arg, "-b") == 0 || strcmp (arg, "--backends") == 0)
            parse_backends (next_argument (argc, argv, &i));
        else if (strcmp (arg, "-s") == 0 || strcmp (arg, "--stages") == 0)
            parse_stages (next_argument (argc, argv, &i));
        else if (strcmp (arg, "-l") == 0 || strcmp (arg, "-L") == 0)
        {
            list_push (&linker_args, arg);
            list_push (&linker_args, next_argument (argc, argv, &i));
        }
        else if ((arg[0] == '-' && arg[1] == 'l' && arg[2] != '\0')
                 || (arg[0] == '-' && arg[1] == 'L' && arg[2] != '\0')
                 || strncmp (arg, "-Wl,", 4) == 0
                 || strncmp (arg, "-fuse-ld=", 9) == 0
                 || strcmp (arg, "-pthread") == 0
                 || strcmp (arg, "-static") == 0
                 || strcmp (arg, "-shared") == 0
                 || strcmp (arg, "-rdynamic") == 0
                 || strcmp (arg, "-pie") == 0
                 || strcmp (arg, "-no-pie") == 0
                 || strcmp (arg, "-v") == 0)
            list_push (&linker_args, arg);
        else if (strcmp (arg, "-Xlinker") == 0 || strcmp (arg, "-u") == 0
                 || strcmp (arg, "-T") == 0 || strcmp (arg, "-z") == 0)
        {
            list_push (&linker_args, arg);
            list_push (&linker_args, next_argument (argc, argv, &i));
        }
        else if (strcmp (arg, "-O") == 0
                 || strcmp (arg, "--backend-opt") == 0)
            backend_opt = next_argument (argc, argv, &i);
        else if (strcmp (arg, "-w") == 0 || strcmp (arg, "--warmup") == 0)
        {
            if (!parse_positive (next_argument (argc, argv, &i), &number))
                die ("warmup must be a positive integer");
            warmup = number;
        }
        else if (strcmp (arg, "-r") == 0 || strcmp (arg, "--runs") == 0)
        {
            if (!parse_positive (next_argument (argc, argv, &i), &number))
                die ("runs must be a positive integer");
            runs = number;
        }
        else if (strcmp (arg, "-o") == 0 || strcmp (arg, "--output") == 0)
            output_dir = next_argument (argc, argv, &i);
        else if (strcmp (arg, "--artifact-dir") == 0)
            artifact_dir = next_argument (argc, argv, &i);
        else if (strcmp (arg, "--linker") == 0)
            linker = next_argument (argc, argv, &i);
        else if (strcmp (arg, "--linker-arg") == 0)
            list_push (&linker_args, next_argument (argc, argv, &i));
        else if (strcmp (arg, "--fearc") == 0)
            fearc = next_argument (argc, argv, &i);
        else if (strcmp (arg, "--hyperfine") == 0)
            hyperfine = next_argument (argc, argv, &i);
        else if (strcmp (arg, "--keep-artifacts") == 0)
            keep_artifacts = 1;
        else if (strcmp (arg, "--show-output") == 0)
            show_output = 1;
        else if (strcmp (arg, "-h") == 0 || strcmp (arg, "--help") == 0)
        {
            usage ();
            exit (EXIT_SUCCESS);
        }
        else if (strcmp (arg, "-V") == 0 || strcmp (arg, "--version") == 0)
        {
            printf ("fear-bench %s\n", VERSION);
            exit (EXIT_SUCCESS);
        }
        else if (strcmp (arg, "--") == 0)
        {
            ++i;
            if (i < argc && benchmark == NULL)
                benchmark = argv[i++];
            if (i < argc)
                die ("unexpected argument");
            break;
        }
        else if (arg[0] == '-')
            die ("unknown option");
        else if (benchmark == NULL)
            benchmark = arg;
        else
            die ("unexpected argument");
        ++i;
    }
    if (benchmark == NULL)
        die ("missing benchmark file");
}

static void
initialize_backends (void)
{
    size_t i;
    char  *object_name;
    char  *binary_name;
    size_t length;
    if (backends == NULL)
    {
        backend_count = 3;
        backends = (Backend *)xmalloc (backend_count * sizeof (Backend));
        for (i = 0; i < backend_count; ++i)
        {
            backends[i].name   = xstrdup (default_backends[i]);
            backends[i].object = NULL;
            backends[i].binary = NULL;
        }
    }
    for (i = 0; i < backend_count; ++i)
    {
        length      = strlen (backends[i].name);
        object_name = (char *)xmalloc (length + 3);
        binary_name = (char *)xmalloc (length + 1);
        memcpy (object_name, backends[i].name, length);
        memcpy (object_name + length, ".o", 3);
        memcpy (binary_name, backends[i].name, length + 1);
        backends[i].object = join_path (artifact_dir, object_name);
        backends[i].binary = join_path (artifact_dir, binary_name);
        free (object_name);
        free (binary_name);
    }
}

static void
validate_configuration (void)
{
    if (!is_regular_file (benchmark))
        die ("benchmark file not found");
    mkdir_p (artifact_dir);
    if (output_dir != NULL)
        mkdir_p (output_dir);
    initialize_backends ();
}

static void
signal_handler (int signal_number)
{ interrupted = signal_number; }

static int
run_process (char *const argv[])
{
    pid_t            pid;
    pid_t            waited;
    int              status;
    struct sigaction action;
    struct sigaction old_int;
    struct sigaction old_term;

    memset (&action, 0, sizeof (action));
    action.sa_handler = signal_handler;
    sigemptyset (&action.sa_mask);
    action.sa_flags = 0;
    interrupted     = 0;
    sigaction (SIGINT, &action, &old_int);
    sigaction (SIGTERM, &action, &old_term);

    pid = fork ();
    if (pid < 0)
    {
        sigaction (SIGINT, &old_int, NULL);
        sigaction (SIGTERM, &old_term, NULL);
        die_errno ("fork failed");
    }
    if (pid == 0)
    {
        action.sa_handler = SIG_DFL;
        sigaction (SIGINT, &action, NULL);
        sigaction (SIGTERM, &action, NULL);
        execvp (argv[0], argv);
        fprintf (stderr, "fear-bench: cannot execute %s: %s\n", argv[0],
                 strerror (errno));
        _exit (127);
    }
    for (;;)
    {
        waited = waitpid (pid, &status, 0);
        if (waited >= 0)
            break;
        if (errno != EINTR)
            die_errno ("waitpid failed");
        if (interrupted != 0)
            kill (pid, (int)interrupted);
    }
    sigaction (SIGINT, &old_int, NULL);
    sigaction (SIGTERM, &old_term, NULL);
    if (interrupted != 0)
        return 128 + (int)interrupted;
    if (WIFEXITED (status))
        return WEXITSTATUS (status);
    if (WIFSIGNALED (status))
        return 128 + WTERMSIG (status);
    return EXIT_FAILURE;
}

static void
run_or_die (char *const argv[])
{
    int status;
    status = run_process (argv);
    if (status != 0)
    {
        fprintf (stderr, "fear-bench: command failed (status %d): %s\n",
                 status, argv[0]);
        exit (status > 0 && status < 256 ? status : EXIT_FAILURE);
    }
}

static char *
shell_quote (const char *value)
{
    size_t length;
    size_t i;
    size_t output_length;
    char  *result;
    char  *out;
    length        = strlen (value);
    output_length = length + 3;
    for (i = 0; i < length; ++i)
    {
        if (value[i] == '\'')
            output_length += 3;
    }
    result = (char *)xmalloc (output_length);
    out    = result;
    *out++ = '\'';
    for (i = 0; i < length; ++i)
    {
        if (value[i] == '\'')
        {
            memcpy (out, "'\\''", 4);
            out += 4;
        }
        else
            *out++ = value[i];
    }
    *out++ = '\'';
    *out   = '\0';
    return result;
}

static char *
build_command (char *const argv[])
{
    size_t capacity;
    size_t used;
    size_t i;
    size_t part_length;
    char  *result;
    char  *quoted;
    capacity  = 128;
    used      = 0;
    result    = (char *)xmalloc (capacity);
    result[0] = '\0';
    for (i = 0; argv[i] != NULL; ++i)
    {
        quoted      = shell_quote (argv[i]);
        part_length = strlen (quoted);
        if (used + part_length + 2 > capacity)
        {
            char *larger;
            while (used + part_length + 2 > capacity)
                capacity *= 2;
            larger = (char *)realloc (result, capacity);
            if (larger == NULL)
                die ("out of memory");
            result = larger;
        }
        if (used != 0)
            result[used++] = ' ';
        memcpy (result + used, quoted, part_length);
        used         += part_length;
        result[used]  = '\0';
        free (quoted);
    }
    return result;
}

static int
check_hyperfine (void)
{
    char *args[3];
    pid_t pid;
    int   status;
    pid_t waited;
    if (hyperfine_checked)
        return hyperfine_available;
    hyperfine_checked = 1;
    args[0]           = (char *)hyperfine;
    args[1]           = "--version";
    args[2]           = NULL;
    pid               = fork ();
    if (pid < 0)
        die_errno ("fork failed");
    if (pid == 0)
    {
        FILE *null_output;
        null_output = freopen ("/dev/null", "w", stdout);
        (void)null_output;
        null_output = freopen ("/dev/null", "w", stderr);
        (void)null_output;
        execvp (args[0], args);
        _exit (127);
    }
    do
    {
        waited = waitpid (pid, &status, 0);
    } while (waited < 0 && errno == EINTR);
    if (waited < 0)
        die_errno ("waitpid failed");
    hyperfine_available = WIFEXITED (status) && WEXITSTATUS (status) == 0;
    return hyperfine_available;
}

static void
run_hyperfine (Stage stage, StringList *commands)
{
    char   warmup_text[32];
    char   runs_text[32];
    char  *json_path;
    char  *args[16];
    size_t n;
    size_t i;
    int    status;

    if (commands->count == 0)
        die ("no commands to benchmark");
    if (!check_hyperfine ())
    {
        tracing_message ("Hyperfine not found; running each command once");
        for (i = 0; i < commands->count; ++i)
        {
            char *shell_args[4];
            shell_args[0] = "/bin/sh";
            shell_args[1] = "-c";
            shell_args[2] = commands->items[i];
            shell_args[3] = NULL;
            run_or_die (shell_args);
        }
        return;
    }
    sprintf (warmup_text, "%lu", warmup);
    sprintf (runs_text, "%lu", runs);
    n         = 0;
    args[n++] = (char *)hyperfine;
    args[n++] = "--warmup";
    args[n++] = warmup_text;
    args[n++] = "--runs";
    args[n++] = runs_text;
    json_path = NULL;
    if (output_dir != NULL)
    {
        char *base;
        base = (char *)xmalloc (strlen (stage_names[stage]) + 6);
        sprintf (base, "%s.json", stage_names[stage]);
        json_path = join_path (output_dir, base);
        free (base);
        args[n++] = "--export-json";
        args[n++] = json_path;
    }
    if (show_output)
        args[n++] = "--show-output";
    for (i = 0; i < commands->count; ++i)
        args[n++] = commands->items[i];
    args[n] = NULL;
    {
        char message[128];
        sprintf (message, "Benchmarking %s", stage_names[stage]);
        tracing_message (message);
    }
    status = run_process (args);
    free (json_path);
    if (status != 0)
    {
        fprintf (stderr, "fear-bench: hyperfine failed (status %d)\n",
                 status);
        exit (status > 0 && status < 256 ? status : EXIT_FAILURE);
    }
}

static void
compile_backend (size_t index)
{
    char *args[9];
    args[0] = (char *)fearc;
    args[1] = "--backend";
    args[2] = backends[index].name;
    args[3] = "--backend-opt";
    args[4] = (char *)backend_opt;
    args[5] = "-o";
    args[6] = backends[index].object;
    args[7] = (char *)benchmark;
    args[8] = NULL;
    run_or_die (args);
}

static void
link_backend (size_t index)
{
    size_t count;
    size_t i;
    char **args;
    count     = 5 + linker_args.count;
    args      = (char **)xmalloc ((count + 1) * sizeof (char *));
    i         = 0;
    args[i++] = (char *)linker;
    args[i++] = backends[index].object;
    {
        size_t j;
        for (j = 0; j < linker_args.count; ++j)
            args[i++] = linker_args.items[j];
    }
    args[i++] = "-o";
    args[i++] = backends[index].binary;
    args[i]   = NULL;
    run_or_die (args);
    free (args);
}

static void
run_compilation (void)
{
    StringList commands;
    size_t     i;
    list_init (&commands);
    for (i = 0; i < backend_count; ++i)
    {
        char *args[9];
        args[0] = (char *)fearc;
        args[1] = "--backend";
        args[2] = backends[i].name;
        args[3] = "--backend-opt";
        args[4] = (char *)backend_opt;
        args[5] = "-o";
        args[6] = backends[i].object;
        args[7] = (char *)benchmark;
        args[8] = NULL;
        {
            char *command;
            command = build_command (args);
            list_push (&commands, command);
            free (command);
        }
    }
    run_hyperfine (STAGE_COMPILATION, &commands);
    list_free (&commands);
}

static void
run_linking (void)
{
    StringList commands;
    size_t     i;
    list_init (&commands);
    for (i = 0; i < backend_count; ++i)
    {
        size_t j;
        size_t n;
        char **args;
        if (!is_regular_file (backends[i].object))
            die ("object file not found; run compilation first");
        args
            = (char **)xmalloc ((linker_args.count + 6) * sizeof (char *));
        n         = 0;
        args[n++] = (char *)linker;
        args[n++] = backends[i].object;
        for (j = 0; j < linker_args.count; ++j)
            args[n++] = linker_args.items[j];
        args[n++] = "-o";
        args[n++] = backends[i].binary;
        args[n]   = NULL;
        {
            char *command;
            command = build_command (args);
            list_push (&commands, command);
            free (command);
        }
        free (args);
    }
    run_hyperfine (STAGE_LINKING, &commands);
    list_free (&commands);
}

static void
prepare_execution (void)
{
    size_t i;
    int    need_compile;
    int    need_link;
    need_compile = 0;
    need_link    = 0;
    for (i = 0; i < backend_count; ++i)
    {
        if (!is_regular_file (backends[i].object))
            need_compile = 1;
        if (!is_executable_file (backends[i].binary))
            need_link = 1;
    }
    if (need_compile)
    {
        tracing_message ("Preparing missing object files");
        for (i = 0; i < backend_count; ++i)
        {
            if (!is_regular_file (backends[i].object))
            {
                char message[256];
                sprintf (message, "Compiling %s", backends[i].name);
                tracing_message (message);
                compile_backend (i);
            }
        }
    }
    if (need_link)
    {
        tracing_message ("Preparing missing executables");
        for (i = 0; i < backend_count; ++i)
        {
            if (!is_executable_file (backends[i].binary))
            {
                if (!is_regular_file (backends[i].object))
                    die ("object file not found");
                {
                    char message[256];
                    sprintf (message, "Linking %s", backends[i].name);
                    tracing_message (message);
                }
                link_backend (i);
            }
        }
    }
}

static void
run_execution (void)
{
    StringList commands;
    size_t     i;
    prepare_execution ();
    list_init (&commands);
    for (i = 0; i < backend_count; ++i)
    {
        char *args[2];
        char *command;
        if (!is_executable_file (backends[i].binary))
            die ("executable not found or not executable");
        args[0] = backends[i].binary;
        args[1] = NULL;
        command = build_command (args);
        list_push (&commands, command);
        free (command);
    }
    run_hyperfine (STAGE_EXECUTION, &commands);
    list_free (&commands);
}

static void
run_single_stage (Stage stage)
{
    size_t i;
    char   message[256];
    if (stage == STAGE_COMPILATION)
    {
        tracing_message ("Running compilation once (without hyperfine)");
        for (i = 0; i < backend_count; ++i)
        {
            sprintf (message, "Compiling with %s", backends[i].name);
            tracing_message (message);
            compile_backend (i);
        }
    }
    else if (stage == STAGE_LINKING)
    {
        tracing_message ("Running linking once (without hyperfine)");
        for (i = 0; i < backend_count; ++i)
        {
            if (!is_regular_file (backends[i].object))
                die ("object file not found");
            sprintf (message, "Linking %s", backends[i].name);
            tracing_message (message);
            link_backend (i);
        }
    }
    else
    {
        tracing_message ("Running execution");
        run_execution ();
    }
}

static void
cleanup (void)
{
    size_t i;
    if (backends != NULL)
    {
        for (i = 0; i < backend_count; ++i)
        {
            free (backends[i].name);
            free (backends[i].object);
            free (backends[i].binary);
        }
        free (backends);
    }
    list_free (&linker_args);
}

int
main (int argc, char **argv)
{
    size_t           i;
    char             message[1024];
    struct sigaction action;

    list_init (&linker_args);
    memset (&action, 0, sizeof (action));
    action.sa_handler = signal_handler;
    sigemptyset (&action.sa_mask);
    sigaction (SIGINT, &action, NULL);
    sigaction (SIGTERM, &action, NULL);

    parse_arguments (argc, argv);
    validate_configuration ();

    fprintf (stdout, "fear-bench: Benchmark: %s\n", benchmark);
    sprintf (message, "Backend optimization: %s", backend_opt);
    tracing_message (message);
    sprintf (message, "Backends:");
    for (i = 0; i < backend_count; ++i)
    {
        size_t used;
        used = strlen (message);
        sprintf (message + used, "%s%s", i == 0 ? " " : ", ",
                 backends[i].name);
    }
    tracing_message (message);
    sprintf (message, "Stages:");
    for (i = 0; i < stage_count; ++i)
    {
        size_t used;
        used = strlen (message);
        sprintf (message + used, "%s%s", i == 0 ? " " : ", ",
                 stage_names[stages[i]]);
    }
    tracing_message (message);
    fprintf (stdout, "fear-bench: Artifact directory: %s\n", artifact_dir);
    sprintf (message, "Warmup: %lu", warmup);
    tracing_message (message);
    sprintf (message, "Runs: %lu", runs);
    tracing_message (message);

    for (i = 0; i < stage_count; ++i)
    {
        if (stage_count == 1)
            run_single_stage (stages[i]);
        else if (stages[i] == STAGE_COMPILATION)
            run_compilation ();
        else if (stages[i] == STAGE_LINKING)
            run_linking ();
        else
            run_execution ();
    }
    if (output_dir != NULL)
        fprintf (stdout, "fear-bench: Results saved to: %s\n", output_dir);
    if (keep_artifacts)
        fprintf (stdout, "fear-bench: Artifacts are stored in: %s\n",
                 artifact_dir);
    cleanup ();
    return EXIT_SUCCESS;
}
