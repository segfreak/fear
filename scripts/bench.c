	.text
	.p2align	4, 0x90
	.type	signal_handler, @function
signal_handler:
	.cfi_startproc
.Lsignal_handler_0:
	movl	%edi, interrupted(%rip)
	ret
	.cfi_endproc
	.size	signal_handler, .-signal_handler
	.p2align	4, 0x90
	.type	die, @function
die:
	.cfi_startproc
.Ldie_0:
	subq	$8, %rsp
	.cfi_def_cfa_offset 16
	.cfi_remember_state
	movq	%rdi, %rdx
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	call	fprintf
	movl	$1, %edi
	call	exit
	.cfi_endproc
	.size	die, .-die
	.p2align	4, 0x90
	.type	run_process, @function
run_process:
	.cfi_startproc
.Lrun_process_0:
	pushq	%rbx
	.cfi_def_cfa_offset 16
	.cfi_offset 3, -16
	pushq	%r12
	.cfi_def_cfa_offset 24
	.cfi_offset 12, -24
	pushq	%r13
	.cfi_def_cfa_offset 32
	.cfi_offset 13, -32
	subq	$480, %rsp
	.cfi_def_cfa_offset 512
	.cfi_remember_state
	movq	%rdi, %rbx
	movq	%rsp, %rdi
	xorl	%esi, %esi
	movl	$152, %edx
	call	memset
	leaq	signal_handler(%rip), %rax
	movq	%rax, (%rsp)
	movq	%rsp, %rdi
	addq	$8, %rdi
	call	sigemptyset
	movl	$0, 136(%rsp)
	movl	$0, interrupted(%rip)
	movl	$2, %edi
	movq	%rsp, %rsi
	leaq	160(%rsp), %rdx
	call	sigaction
	movq	%rsp, %rsi
	leaq	320(%rsp), %rdx
	movl	$15, %edi
	call	sigaction
	call	fork
	movq	%rax, %r12
	testl	%r12d, %r12d
	jl	.Lrun_process_13
.Lrun_process_1:
	testl	%r12d, %r12d
	je	.Lrun_process_14
.Lrun_process_2:
	leaq	472(%rsp), %rsi
	movq	%r12, %rdi
	xorl	%edx, %edx
	call	waitpid
	testl	%eax, %eax
	jge	.Lrun_process_6
.Lrun_process_3:
	call	__errno_location
	cmpl	$4, (%rax)
	jne	.Lrun_process_12
.Lrun_process_4:
	movl	interrupted(%rip), %eax
	testl	%eax, %eax
	je	.Lrun_process_2
.Lrun_process_5:
	movl	interrupted(%rip), %esi
	movq	%r12, %rdi
	call	kill
	jmp	.Lrun_process_2
.Lrun_process_6:
	leaq	160(%rsp), %rsi
	movl	$2, %edi
	xorl	%edx, %edx
	call	sigaction
	leaq	320(%rsp), %rsi
	movl	$15, %edi
	xorl	%edx, %edx
	call	sigaction
	movl	interrupted(%rip), %eax
	testl	%eax, %eax
	jne	.Lrun_process_10
.Lrun_process_7:
	movl	472(%rsp), %eax
	movq	%rax, %rcx
	andl	$127, %ecx
	je	.Lrun_process_11
.Lrun_process_8:
	movl	$1, %edx
	leal	1(%rcx), %eax
	movsbl	%al, %eax
	sarl	$1, %eax
	addl	$128, %ecx
	testl	%eax, %eax
	cmovgl	%ecx, %edx
	movq	%rdx, %rax
.Lrun_process_9:
	addq	$480, %rsp
	.cfi_def_cfa_offset 32
	popq	%r13
	.cfi_restore 13
	.cfi_def_cfa_offset 24
	popq	%r12
	.cfi_restore 12
	.cfi_def_cfa_offset 16
	popq	%rbx
	.cfi_restore 3
	.cfi_def_cfa_offset 8
	ret
	.cfi_restore_state
	.cfi_remember_state
.Lrun_process_10:
	movl	interrupted(%rip), %eax
	addl	$128, %eax
	jmp	.Lrun_process_9
.Lrun_process_11:
	andl	$65280, %eax
	sarl	$8, %eax
	jmp	.Lrun_process_9
.Lrun_process_12:
	movq	stderr(%rip), %rbx
	call	__errno_location
	movl	(%rax), %edi
	call	strerror
	movq	%rax, %r12
	movq	%rbx, %rdi
	leaq	.Lstr.13(%rip), %rsi
	xorl	%eax, %eax
	leaq	.Lstr.101(%rip), %rdx
	movq	%r12, %rcx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lrun_process_13:
	leaq	160(%rsp), %rsi
	movl	$2, %edi
	xorl	%edx, %edx
	call	sigaction
	leaq	320(%rsp), %rsi
	movl	$15, %edi
	xorl	%edx, %edx
	call	sigaction
	movq	stderr(%rip), %rbx
	call	__errno_location
	movl	(%rax), %edi
	call	strerror
	movq	%rax, %r12
	movq	%rbx, %rdi
	leaq	.Lstr.13(%rip), %rsi
	xorl	%eax, %eax
	leaq	.Lstr.99(%rip), %rdx
	movq	%r12, %rcx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lrun_process_14:
	movq	$0, (%rsp)
	movq	%rsp, %rsi
	movl	$2, %edi
	xorl	%edx, %edx
	call	sigaction
	movq	%rsp, %rsi
	movl	$15, %edi
	xorl	%edx, %edx
	call	sigaction
	movq	(%rbx), %rdi
	movq	%rbx, %rsi
	call	execvp
	movq	stderr(%rip), %r12
	movq	(%rbx), %rbx
	call	__errno_location
	movl	(%rax), %edi
	call	strerror
	movq	%rax, %r13
	movq	%r12, %rdi
	movq	%rbx, %rdx
	xorl	%eax, %eax
	leaq	.Lstr.100(%rip), %rsi
	movq	%r13, %rcx
	call	fprintf
	movl	$127, %edi
	call	_exit
	.cfi_endproc
	.size	run_process, .-run_process
	.p2align	4, 0x90
	.type	compile_backend, @function
compile_backend:
	.cfi_startproc
.Lcompile_backend_0:
	pushq	%rbx
	.cfi_def_cfa_offset 16
	.cfi_offset 3, -16
	subq	$80, %rsp
	.cfi_def_cfa_offset 96
	.cfi_remember_state
	movq	fearc(%rip), %rax
	movq	%rax, (%rsp)
	leaq	.Lstr.125(%rip), %rax
	movq	%rax, 8(%rsp)
	movq	backends(%rip), %rax
	leaq	(%rdi,%rdi,2), %rcx
	movq	(%rax,%rcx,8), %rdx
	movq	%rdx, 16(%rsp)
	leaq	.Lstr.70(%rip), %rdx
	movq	%rdx, 24(%rsp)
	movq	backend_opt(%rip), %rdx
	movq	%rdx, 32(%rsp)
	leaq	.Lstr.77(%rip), %rdx
	movq	%rdx, 40(%rsp)
	movq	8(%rax,%rcx,8), %rax
	movq	%rax, 48(%rsp)
	movq	benchmark(%rip), %rax
	movq	%rax, 56(%rsp)
	movq	$0, 64(%rsp)
	movq	%rsp, %rdi
	call	run_process
	movq	%rax, %rbx
	testl	%ebx, %ebx
	jne	.Lcompile_backend_2
.Lcompile_backend_1:
	addq	$80, %rsp
	.cfi_def_cfa_offset 16
	popq	%rbx
	.cfi_restore 3
	.cfi_def_cfa_offset 8
	ret
	.cfi_restore_state
	.cfi_remember_state
.Lcompile_backend_2:
	movq	stderr(%rip), %rdi
	movq	(%rsp), %rcx
	movq	%rbx, %rdx
	xorl	%eax, %eax
	leaq	.Lstr.102(%rip), %rsi
	call	fprintf
	movl	$1, %edi
	leal	-1(%rbx), %eax
	cmpl	$254, %eax
	cmovbel	%ebx, %edi
	call	exit
	.cfi_endproc
	.size	compile_backend, .-compile_backend
	.p2align	4, 0x90
	.type	link_backend, @function
link_backend:
	.cfi_startproc
.Llink_backend_0:
	pushq	%rbx
	.cfi_def_cfa_offset 16
	.cfi_offset 3, -16
	pushq	%r12
	.cfi_def_cfa_offset 24
	.cfi_offset 12, -24
	subq	$8, %rsp
	.cfi_def_cfa_offset 32
	.cfi_remember_state
	movq	%rdi, %r12
	movq	linker_args+8(%rip), %rdi
	movl	$1, %ecx
	addq	$6, %rdi
	shlq	$3, %rdi
	testq	%rdi, %rdi
	cmoveq	%rcx, %rdi
	call	malloc
	movq	%rax, %rbx
	testq	%rbx, %rbx
	je	.Llink_backend_6
.Llink_backend_1:
	movq	linker(%rip), %rax
	xorl	%edx, %edx
	movq	%rax, (%rbx)
	movq	backends(%rip), %rax
	leaq	(%r12,%r12,2), %r8
	shlq	$3, %r8
	movq	8(%rax,%r8,1), %rax
	movq	%rax, 8(%rbx)
	movq	linker_args+8(%rip), %rax
	movl	$2, %ecx
	jmp	.Llink_backend_3
.Llink_backend_2:
	movq	linker_args(%rip), %rdi
	leaq	1(%rcx), %rsi
	movq	(%rdi,%rdx,8), %rdi
	addq	$1, %rdx
	movq	%rdi, (%rbx,%rcx,8)
	movq	%rsi, %rcx
.Llink_backend_3:
	cmpq	%rax, %rdx
	jb	.Llink_backend_2
.Llink_backend_4:
	leaq	.Lstr.77(%rip), %rdx
	movq	%rbx, %rdi
	movq	%rdx, (%rbx,%rcx,8)
	leaq	1(%rcx), %rax
	movq	backends(%rip), %rcx
	movq	16(%rcx,%r8,1), %rcx
	movq	%rcx, (%rbx,%rax,8)
	movq	$0, 8(%rbx,%rax,8)
	call	run_process
	movq	%rax, %r12
	testl	%r12d, %r12d
	jne	.Llink_backend_7
.Llink_backend_5:
	movq	%rbx, %rdi
	addq	$8, %rsp
	.cfi_def_cfa_offset 24
	popq	%r12
	.cfi_restore 12
	.cfi_def_cfa_offset 16
	popq	%rbx
	.cfi_restore 3
	.cfi_def_cfa_offset 8
	jmp	free
	.cfi_restore_state
	.cfi_remember_state
.Llink_backend_6:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.14(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Llink_backend_7:
	movq	stderr(%rip), %rdi
	movq	(%rbx), %rcx
	movq	%r12, %rdx
	xorl	%eax, %eax
	leaq	.Lstr.102(%rip), %rsi
	call	fprintf
	movl	$1, %edi
	leal	-1(%r12), %eax
	cmpl	$254, %eax
	cmovbel	%r12d, %edi
	call	exit
	.cfi_endproc
	.size	link_backend, .-link_backend
	.p2align	4, 0x90
	.type	mkdir_p, @function
mkdir_p:
	.cfi_startproc
.Lmkdir_p_0:
	pushq	%rbx
	.cfi_def_cfa_offset 16
	.cfi_offset 3, -16
	pushq	%r12
	.cfi_def_cfa_offset 24
	.cfi_offset 12, -24
	pushq	%r13
	.cfi_def_cfa_offset 32
	.cfi_offset 13, -32
	pushq	%r14
	.cfi_def_cfa_offset 40
	.cfi_offset 14, -40
	subq	$152, %rsp
	.cfi_def_cfa_offset 192
	.cfi_remember_state
	movq	%rdi, %r12
	testq	%r12, %r12
	je	.Lmkdir_p_19
.Lmkdir_p_1:
	cmpb	$0, (%r12)
	je	.Lmkdir_p_19
.Lmkdir_p_2:
	call	strlen
	movq	%rax, %r13
	movl	$1, %ecx
	addq	$1, %r13
	movq	%r13, %rdi
	cmoveq	%rcx, %rdi
	call	malloc
	movq	%rax, %rbx
	testq	%rbx, %rbx
	je	.Lmkdir_p_20
.Lmkdir_p_3:
	movq	%rbx, %rdi
	movq	%r12, %rsi
	movq	%r13, %rdx
	call	memcpy
	movq	%rbx, %rdi
	call	strlen
	movq	%rax, %r8
	cmpq	$1, %rax
	jbe	.Lmkdir_p_6
.Lmkdir_p_4:
	subq	$1, %r8
	cmpb	$47, (%rbx,%r8,1)
	jne	.Lmkdir_p_6
.Lmkdir_p_5:
	movb	$0, (%rbx,%r8,1)
	cmpq	$1, %r8
	ja	.Lmkdir_p_4
.Lmkdir_p_6:
	leaq	1(%rbx), %r12
	jmp	.Lmkdir_p_10
.Lmkdir_p_7:
	movb	$0, (%r12)
	cmpb	$0, (%rbx)
	jne	.Lmkdir_p_13
.Lmkdir_p_8:
	movb	%r13b, (%r12)
	testb	%r13b, %r13b
	je	.Lmkdir_p_18
.Lmkdir_p_9:
	addq	$1, %r12
.Lmkdir_p_10:
	movzbl	(%r12), %r13d
	cmpb	$47, %r13b
	je	.Lmkdir_p_7
.Lmkdir_p_11:
	testb	%r13b, %r13b
	je	.Lmkdir_p_7
.Lmkdir_p_12:
	jmp	.Lmkdir_p_9
.Lmkdir_p_13:
	movq	%rbx, %rdi
	movl	$493, %esi
	call	mkdir
	testl	%eax, %eax
	je	.Lmkdir_p_8
.Lmkdir_p_14:
	call	__errno_location
	movl	(%rax), %r14d
	cmpl	$17, %r14d
	jne	.Lmkdir_p_17
.Lmkdir_p_15:
	movq	%rsp, %rsi
	movq	%rbx, %rdi
	call	stat
	testl	%eax, %eax
	jne	.Lmkdir_p_17
.Lmkdir_p_16:
	movl	24(%rsp), %eax
	andl	$61440, %eax
	cmpl	$16384, %eax
	sete	%al
	movzbl	%al, %eax
	testl	%eax, %eax
	jne	.Lmkdir_p_8
.Lmkdir_p_17:
	call	__errno_location
	movq	%rax, %r12
	movq	%rbx, %rdi
	movl	%r14d, (%r12)
	call	free
	movq	stderr(%rip), %rbx
	movl	(%r12), %edi
	call	strerror
	movq	%rax, %r12
	movq	%rbx, %rdi
	leaq	.Lstr.13(%rip), %rsi
	xorl	%eax, %eax
	leaq	.Lstr.17(%rip), %rdx
	movq	%r12, %rcx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmkdir_p_18:
	movq	%rbx, %rdi
	call	free
	addq	$152, %rsp
	.cfi_def_cfa_offset 40
	popq	%r14
	.cfi_restore 14
	.cfi_def_cfa_offset 32
	popq	%r13
	.cfi_restore 13
	.cfi_def_cfa_offset 24
	popq	%r12
	.cfi_restore 12
	.cfi_def_cfa_offset 16
	popq	%rbx
	.cfi_restore 3
	.cfi_def_cfa_offset 8
	ret
	.cfi_restore_state
	.cfi_remember_state
.Lmkdir_p_19:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.16(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmkdir_p_20:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.14(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmkdir_p_21:
.Lmkdir_p_22:
.Lmkdir_p_23:
	.cfi_endproc
	.size	mkdir_p, .-mkdir_p
	.p2align	4, 0x90
	.type	run_hyperfine, @function
run_hyperfine:
	.cfi_startproc
.Lrun_hyperfine_0:
	pushq	%rbx
	.cfi_def_cfa_offset 16
	.cfi_offset 3, -16
	pushq	%rbp
	.cfi_def_cfa_offset 24
	.cfi_offset 6, -24
	pushq	%r12
	.cfi_def_cfa_offset 32
	.cfi_offset 12, -32
	pushq	%r13
	.cfi_def_cfa_offset 40
	.cfi_offset 13, -40
	pushq	%r14
	.cfi_def_cfa_offset 48
	.cfi_offset 14, -48
	pushq	%r15
	.cfi_def_cfa_offset 56
	.cfi_offset 15, -56
	subq	$360, %rsp
	.cfi_def_cfa_offset 416
	.cfi_remember_state
	movq	%rdi, 128(%rsp)
	movq	%rsi, %rbx
	cmpq	$0, 8(%rbx)
	je	.Lrun_hyperfine_31
.Lrun_hyperfine_1:
	cmpl	$0, hyperfine_checked(%rip)
	je	.Lrun_hyperfine_17
.Lrun_hyperfine_2:
	movl	hyperfine_available(%rip), %eax
.Lrun_hyperfine_3:
	testl	%eax, %eax
	jne	.Lrun_hyperfine_20
.Lrun_hyperfine_4:
	movq	stdout(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.11(%rip), %rsi
	leaq	.Lstr.113(%rip), %rdx
	call	fprintf
	movq	stdout(%rip), %rdi
	call	fflush
	xorl	%r12d, %r12d
	jmp	.Lrun_hyperfine_7
.Lrun_hyperfine_5:
	leaq	.Lstr.114(%rip), %rax
	movq	%rax, (%rsp)
	leaq	.Lstr.115(%rip), %rax
	movq	%rax, 8(%rsp)
	movq	(%rbx), %rax
	movq	(%rax,%r12,8), %rax
	movq	%rax, 16(%rsp)
	movq	$0, 24(%rsp)
	movq	%rsp, %rdi
	call	run_process
	movq	%rax, %r13
	testl	%r13d, %r13d
	jne	.Lrun_hyperfine_29
.Lrun_hyperfine_6:
	addq	$1, %r12
.Lrun_hyperfine_7:
	cmpq	8(%rbx), %r12
	jb	.Lrun_hyperfine_5
.Lrun_hyperfine_8:
	addq	$360, %rsp
	.cfi_def_cfa_offset 56
	popq	%r15
	.cfi_restore 15
	.cfi_def_cfa_offset 48
	popq	%r14
	.cfi_restore 14
	.cfi_def_cfa_offset 40
	popq	%r13
	.cfi_restore 13
	.cfi_def_cfa_offset 32
	popq	%r12
	.cfi_restore 12
	.cfi_def_cfa_offset 24
	popq	%rbp
	.cfi_restore 6
	.cfi_def_cfa_offset 16
	popq	%rbx
	.cfi_restore 3
	.cfi_def_cfa_offset 8
	ret
	.cfi_restore_state
	.cfi_remember_state
.Lrun_hyperfine_9:
	call	__errno_location
	cmpl	$4, (%rax)
	jne	.Lrun_hyperfine_30
.Lrun_hyperfine_10:
	leaq	344(%rsp), %rsi
	movq	%r13, %rdi
	xorl	%edx, %edx
	call	waitpid
	testl	%eax, %eax
	jl	.Lrun_hyperfine_9
.Lrun_hyperfine_11:
	movl	344(%rsp), %eax
	movb	$0, %cl
	testl	$127, %eax
	je	.Lrun_hyperfine_26
.Lrun_hyperfine_12:
	movzbl	%cl, %eax
	movl	%eax, hyperfine_available(%rip)
	jmp	.Lrun_hyperfine_3
.Lrun_hyperfine_13:
	movq	(%rbx), %rdi
	leaq	1(%rdx), %rsi
	movq	(%rdi,%rcx,8), %rdi
	addq	$1, %rcx
	movq	%rdi, (%rsp,%rdx,8)
	movq	%rsi, %rdx
.Lrun_hyperfine_14:
	cmpq	%rax, %rcx
	jb	.Lrun_hyperfine_13
.Lrun_hyperfine_15:
	movq	$0, (%rsp,%rdx,8)
	movl	128(%rsp), %eax
	leaq	stage_names(%rip), %rcx
	movq	(%rcx,%rax,8), %rdx
	leaq	128(%rsp), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.123(%rip), %rsi
	call	sprintf
	movq	stdout(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.11(%rip), %rsi
	leaq	128(%rsp), %rdx
	call	fprintf
	movq	stdout(%rip), %rdi
	call	fflush
	movq	%rsp, %rdi
	call	run_process
	movq	%rax, %rbx
	movq	%r14, %rdi
	call	free
	testl	%ebx, %ebx
	je	.Lrun_hyperfine_8
.Lrun_hyperfine_16:
	movq	stderr(%rip), %rdi
	movq	%rbx, %rdx
	xorl	%eax, %eax
	leaq	.Lstr.124(%rip), %rsi
	call	fprintf
	movl	$1, %edi
	leal	-1(%rbx), %eax
	cmpl	$254, %eax
	cmovbel	%ebx, %edi
	call	exit
.Lrun_hyperfine_17:
	movl	$1, hyperfine_checked(%rip)
	movq	hyperfine(%rip), %rax
	movq	%rax, 320(%rsp)
	leaq	.Lstr.89(%rip), %rax
	movq	%rax, 328(%rsp)
	movq	$0, 336(%rsp)
	call	fork
	movq	%rax, %r13
	testl	%r13d, %r13d
	jl	.Lrun_hyperfine_32
.Lrun_hyperfine_18:
	testl	%r13d, %r13d
	jne	.Lrun_hyperfine_10
.Lrun_hyperfine_19:
	movq	stdout(%rip), %rdx
	leaq	.Lstr.107(%rip), %rdi
	leaq	.Lstr.108(%rip), %rsi
	call	freopen
	movq	stderr(%rip), %rdx
	leaq	.Lstr.107(%rip), %rdi
	leaq	.Lstr.108(%rip), %rsi
	call	freopen
	movq	320(%rsp), %rdi
	leaq	320(%rsp), %rsi
	call	execvp
	movl	$127, %edi
	call	_exit
.Lrun_hyperfine_20:
	movq	warmup(%rip), %rdx
	leaq	256(%rsp), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.116(%rip), %rsi
	call	sprintf
	movq	runs(%rip), %rdx
	leaq	288(%rsp), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.116(%rip), %rsi
	call	sprintf
	movq	hyperfine(%rip), %rax
	movq	%rax, (%rsp)
	leaq	.Lstr.72(%rip), %rax
	movq	%rax, 8(%rsp)
	leaq	256(%rsp), %rax
	movq	%rax, 16(%rsp)
	leaq	.Lstr.75(%rip), %rax
	movq	%rax, 24(%rsp)
	leaq	288(%rsp), %rax
	movq	%rax, 32(%rsp)
	cmpq	$0, output_dir(%rip)
	je	.Lrun_hyperfine_28
.Lrun_hyperfine_21:
	movl	128(%rsp), %eax
	leaq	stage_names(%rip), %rcx
	movq	(%rcx,%rax,8), %r14
	movq	%r14, %rdi
	call	strlen
	addq	$6, %rax
	movl	$1, %edx
	cmoveq	%rdx, %rax
	movq	%rax, %rdi
	call	malloc
	movq	%rax, %r13
	testq	%r13, %r13
	je	.Lrun_hyperfine_33
.Lrun_hyperfine_22:
	movq	%r13, %rdi
	movq	%r14, %rdx
	xorl	%eax, %eax
	leaq	.Lstr.120(%rip), %rsi
	call	sprintf
	movq	output_dir(%rip), %rbp
	movq	%rbp, %rdi
	call	strlen
	movq	%rax, %r12
	movq	%r13, %rdi
	call	strlen
	movq	%rax, %r15
	movl	$1, %ecx
	leaq	(%r12,%r15,1), %rdi
	addq	$2, %rdi
	cmoveq	%rcx, %rdi
	call	malloc
	movq	%rax, %r14
	testq	%r14, %r14
	je	.Lrun_hyperfine_34
.Lrun_hyperfine_23:
	movq	%r14, %rdi
	movq	%rbp, %rsi
	movq	%r12, %rdx
	call	memcpy
	addq	%r14, %r12
	movq	%r13, %rsi
	movb	$47, (%r12)
	addq	$1, %r12
	addq	$1, %r15
	movq	%r12, %rdi
	movq	%r15, %rdx
	call	memcpy
	movq	%r13, %rdi
	call	free
	leaq	.Lstr.121(%rip), %rax
	movq	%rax, 40(%rsp)
	movq	%r14, 48(%rsp)
	movl	$7, %eax
.Lrun_hyperfine_24:
	movq	%rax, %rdx
	cmpl	$0, show_output(%rip)
	jne	.Lrun_hyperfine_27
.Lrun_hyperfine_25:
	movq	8(%rbx), %rax
	xorl	%ecx, %ecx
	jmp	.Lrun_hyperfine_14
.Lrun_hyperfine_26:
	andl	$65280, %eax
	sarl	$8, %eax
	cmpl	$0, %eax
	sete	%cl
	jmp	.Lrun_hyperfine_12
.Lrun_hyperfine_27:
	leaq	.Lstr.85(%rip), %rdx
	movq	%rdx, (%rsp,%rax,8)
	leaq	1(%rax), %rcx
	movq	%rcx, %rdx
	jmp	.Lrun_hyperfine_25
.Lrun_hyperfine_28:
	movl	$5, %eax
	xorl	%r14d, %r14d
	jmp	.Lrun_hyperfine_24
.Lrun_hyperfine_29:
	movq	stderr(%rip), %rdi
	movq	(%rsp), %rcx
	movq	%r13, %rdx
	xorl	%eax, %eax
	leaq	.Lstr.102(%rip), %rsi
	call	fprintf
	movl	$1, %edi
	leal	-1(%r13), %eax
	cmpl	$254, %eax
	cmovbel	%r13d, %edi
	call	exit
.Lrun_hyperfine_30:
	movq	stderr(%rip), %rbx
	call	__errno_location
	movl	(%rax), %edi
	call	strerror
	movq	%rax, %r12
	movq	%rbx, %rdi
	leaq	.Lstr.13(%rip), %rsi
	xorl	%eax, %eax
	leaq	.Lstr.101(%rip), %rdx
	movq	%r12, %rcx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lrun_hyperfine_31:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.112(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lrun_hyperfine_32:
	movq	stderr(%rip), %rbx
	call	__errno_location
	movl	(%rax), %edi
	call	strerror
	movq	%rax, %r12
	movq	%rbx, %rdi
	leaq	.Lstr.13(%rip), %rsi
	xorl	%eax, %eax
	leaq	.Lstr.99(%rip), %rdx
	movq	%r12, %rcx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lrun_hyperfine_33:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.14(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lrun_hyperfine_34:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.14(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lrun_hyperfine_35:
.Lrun_hyperfine_36:
.Lrun_hyperfine_37:
.Lrun_hyperfine_38:
	.cfi_endproc
	.size	run_hyperfine, .-run_hyperfine
	.p2align	4, 0x90
	.type	build_command, @function
build_command:
	.cfi_startproc
.Lbuild_command_0:
	pushq	%rbx
	.cfi_def_cfa_offset 16
	.cfi_offset 3, -16
	pushq	%rbp
	.cfi_def_cfa_offset 24
	.cfi_offset 6, -24
	pushq	%r12
	.cfi_def_cfa_offset 32
	.cfi_offset 12, -32
	pushq	%r13
	.cfi_def_cfa_offset 40
	.cfi_offset 13, -40
	pushq	%r14
	.cfi_def_cfa_offset 48
	.cfi_offset 14, -48
	pushq	%r15
	.cfi_def_cfa_offset 56
	.cfi_offset 15, -56
	subq	$24, %rsp
	.cfi_def_cfa_offset 80
	.cfi_remember_state
	movq	%rdi, 16(%rsp)
	movl	$128, %edi
	call	malloc
	testq	%rax, %rax
	je	.Lbuild_command_22
.Lbuild_command_1:
	xorl	%ecx, %ecx
	movb	$0, (%rax)
	xorl	%r12d, %r12d
	movl	$128, %r13d
	movq	%rcx, (%rsp)
	movq	%rax, 8(%rsp)
.Lbuild_command_2:
	movq	16(%rsp), %r10
	movq	(%rsp), %rax
	movq	(%r10,%rax,8), %r15
	testq	%r15, %r15
	je	.Lbuild_command_19
.Lbuild_command_3:
	movq	%r15, %rdi
	call	strlen
	movq	%rax, %rbp
	leaq	3(%rbp), %rdi
	xorl	%r8d, %r8d
	cmpq	$0, %rbp
	setne	%bl
	testb	%bl, %bl
	je	.Lbuild_command_5
.Lbuild_command_4:
	leaq	3(%rdi), %rax
	cmpb	$39, (%r15,%r8,1)
	cmoveq	%rax, %rdi
	addq	$1, %r8
	cmpq	%rbp, %r8
	jb	.Lbuild_command_4
.Lbuild_command_5:
	testq	%rdi, %rdi
	movl	$1, %edx
	cmoveq	%rdx, %rdi
	call	malloc
	movq	%rax, %r14
	testq	%r14, %r14
	je	.Lbuild_command_20
.Lbuild_command_6:
	movb	$39, (%r14)
	leaq	1(%r14), %rdx
	xorl	%ecx, %ecx
	testb	%bl, %bl
	jne	.Lbuild_command_10
.Lbuild_command_7:
	jmp	.Lbuild_command_12
.Lbuild_command_8:
	movl	$656890919, (%rdx)
	addq	$4, %rdx
.Lbuild_command_9:
	addq	$1, %rcx
	cmpq	%rbp, %rcx
	jae	.Lbuild_command_12
.Lbuild_command_10:
	movzbl	(%r15,%rcx,1), %eax
	cmpb	$39, %al
	je	.Lbuild_command_8
.Lbuild_command_11:
	movb	%al, (%rdx)
	leaq	1(%rdx), %rsi
	movq	%rsi, %rdx
	jmp	.Lbuild_command_9
.Lbuild_command_12:
	movb	$39, (%rdx)
	movb	$0, 1(%rdx)
	movq	%r14, %rdi
	call	strlen
	movq	%rax, %r15
	leaq	(%r15,%r12,1), %rcx
	addq	$2, %rcx
	cmpq	%r13, %rcx
	jbe	.Lbuild_command_18
.Lbuild_command_13:
	addq	%r13, %r13
	cmpq	%r13, %rcx
	ja	.Lbuild_command_13
.Lbuild_command_14:
	movq	8(%rsp), %rdi
	movq	%r13, %rsi
	call	realloc
	movq	%rax, %rbx
	testq	%rax, %rax
	je	.Lbuild_command_21
.Lbuild_command_15:
	testq	%r12, %r12
	je	.Lbuild_command_17
.Lbuild_command_16:
	movb	$32, (%rbx,%r12,1)
	leaq	1(%r12), %rax
	movq	%rax, %r12
.Lbuild_command_17:
	movq	%r14, %rsi
	movq	%r15, %rdx
	leaq	(%rbx,%r12,1), %rdi
	call	memcpy
	addq	%r15, %r12
	movq	%r14, %rdi
	movb	$0, (%rbx,%r12,1)
	call	free
	movq	(%rsp), %rax
	addq	$1, %rax
	movq	%rax, (%rsp)
	movq	%rbx, 8(%rsp)
	jmp	.Lbuild_command_2
.Lbuild_command_18:
	movq	8(%rsp), %rbx
	jmp	.Lbuild_command_15
.Lbuild_command_19:
	movq	8(%rsp), %rax
	addq	$24, %rsp
	.cfi_def_cfa_offset 56
	popq	%r15
	.cfi_restore 15
	.cfi_def_cfa_offset 48
	popq	%r14
	.cfi_restore 14
	.cfi_def_cfa_offset 40
	popq	%r13
	.cfi_restore 13
	.cfi_def_cfa_offset 32
	popq	%r12
	.cfi_restore 12
	.cfi_def_cfa_offset 24
	popq	%rbp
	.cfi_restore 6
	.cfi_def_cfa_offset 16
	popq	%rbx
	.cfi_restore 3
	.cfi_def_cfa_offset 8
	ret
	.cfi_restore_state
	.cfi_remember_state
.Lbuild_command_20:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.14(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lbuild_command_21:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.14(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lbuild_command_22:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.14(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lbuild_command_23:
.Lbuild_command_24:
.Lbuild_command_25:
.Lbuild_command_26:
.Lbuild_command_27:
.Lbuild_command_28:
.Lbuild_command_29:
.Lbuild_command_30:
.Lbuild_command_31:
.Lbuild_command_32:
.Lbuild_command_33:
.Lbuild_command_34:
	.cfi_endproc
	.size	build_command, .-build_command
	.p2align	4, 0x90
	.type	list_push, @function
list_push:
	.cfi_startproc
.Llist_push_0:
	pushq	%rbx
	.cfi_def_cfa_offset 16
	.cfi_offset 3, -16
	pushq	%r12
	.cfi_def_cfa_offset 24
	.cfi_offset 12, -24
	pushq	%r13
	.cfi_def_cfa_offset 32
	.cfi_offset 13, -32
	pushq	%r14
	.cfi_def_cfa_offset 40
	.cfi_offset 14, -40
	pushq	%r15
	.cfi_def_cfa_offset 48
	.cfi_offset 15, -48
	.cfi_remember_state
	movq	%rdi, %r12
	movq	%rsi, %rbx
	movq	8(%r12), %rcx
	movq	16(%r12), %rax
	cmpq	%rax, %rcx
	jne	.Llist_push_3
.Llist_push_1:
	movq	(%r12), %rdi
	movl	$8, %ecx
	leaq	(%rax,%rax,1), %r13
	testq	%rax, %rax
	cmoveq	%rcx, %r13
	movq	%r13, %rsi
	shlq	$3, %rsi
	call	realloc
	testq	%rax, %rax
	je	.Llist_push_6
.Llist_push_2:
	movq	%rax, (%r12)
	movq	%r13, 16(%r12)
.Llist_push_3:
	movq	(%r12), %r13
	movq	8(%r12), %r14
	movq	%rbx, %rdi
	leaq	1(%r14), %rax
	movq	%rax, 8(%r12)
	call	strlen
	movq	%rax, %r12
	movl	$1, %ecx
	addq	$1, %r12
	movq	%r12, %rdi
	cmoveq	%rcx, %rdi
	call	malloc
	movq	%rax, %r15
	testq	%r15, %r15
	je	.Llist_push_5
.Llist_push_4:
	movq	%r15, %rdi
	movq	%rbx, %rsi
	movq	%r12, %rdx
	call	memcpy
	movq	%r15, (%r13,%r14,8)
	popq	%r15
	.cfi_restore 15
	.cfi_def_cfa_offset 40
	popq	%r14
	.cfi_restore 14
	.cfi_def_cfa_offset 32
	popq	%r13
	.cfi_restore 13
	.cfi_def_cfa_offset 24
	popq	%r12
	.cfi_restore 12
	.cfi_def_cfa_offset 16
	popq	%rbx
	.cfi_restore 3
	.cfi_def_cfa_offset 8
	ret
	.cfi_restore_state
	.cfi_remember_state
.Llist_push_5:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.14(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Llist_push_6:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.14(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
	.cfi_endproc
	.size	list_push, .-list_push
	.p2align	4, 0x90
	.type	run_execution, @function
run_execution:
	.cfi_startproc
.Lrun_execution_0:
	pushq	%rbx
	.cfi_def_cfa_offset 16
	.cfi_offset 3, -16
	pushq	%r12
	.cfi_def_cfa_offset 24
	.cfi_offset 12, -24
	pushq	%r13
	.cfi_def_cfa_offset 32
	.cfi_offset 13, -32
	pushq	%r14
	.cfi_def_cfa_offset 40
	.cfi_offset 14, -40
	subq	$424, %rsp
	.cfi_def_cfa_offset 464
	.cfi_remember_state
	xorl	%r12d, %r12d
	xorl	%r13d, %r13d
	movq	%r13, %rbx
	jmp	.Lrun_execution_3
.Lrun_execution_1:
	movl	$1, %r13d
.Lrun_execution_2:
	movq	backends(%rip), %rax
	movl	$1, %esi
	movq	16(%rax,%r14,1), %rdi
	call	access
	testl	%eax, %eax
	movl	$1, %ecx
	cmovnel	%ecx, %ebx
	addq	$1, %r12
.Lrun_execution_3:
	cmpq	backend_count(%rip), %r12
	jae	.Lrun_execution_7
.Lrun_execution_4:
	movq	backends(%rip), %rax
	leaq	(%r12,%r12,2), %r14
	shlq	$3, %r14
	movq	8(%rax,%r14,1), %rdi
	leaq	256(%rsp), %rsi
	call	stat
	testl	%eax, %eax
	jne	.Lrun_execution_1
.Lrun_execution_5:
	movl	280(%rsp), %eax
	andl	$61440, %eax
	cmpl	$32768, %eax
	jne	.Lrun_execution_1
.Lrun_execution_6:
	jmp	.Lrun_execution_2
.Lrun_execution_7:
	testl	%r13d, %r13d
	je	.Lrun_execution_15
.Lrun_execution_8:
	movq	stdout(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.11(%rip), %rsi
	leaq	.Lstr.134(%rip), %rdx
	call	fprintf
	movq	stdout(%rip), %rdi
	call	fflush
	xorl	%r12d, %r12d
	jmp	.Lrun_execution_11
.Lrun_execution_9:
	movq	backends(%rip), %rax
	movq	(%rax,%r13,1), %rdx
	movq	%rsp, %rdi
	xorl	%eax, %eax
	leaq	.Lstr.135(%rip), %rsi
	call	sprintf
	movq	stdout(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.11(%rip), %rsi
	movq	%rsp, %rdx
	call	fprintf
	movq	stdout(%rip), %rdi
	call	fflush
	movq	%r12, %rdi
	call	compile_backend
.Lrun_execution_10:
	addq	$1, %r12
.Lrun_execution_11:
	cmpq	backend_count(%rip), %r12
	jae	.Lrun_execution_15
.Lrun_execution_12:
	movq	backends(%rip), %rax
	leaq	(%r12,%r12,2), %r13
	shlq	$3, %r13
	movq	8(%rax,%r13,1), %rdi
	leaq	256(%rsp), %rsi
	call	stat
	testl	%eax, %eax
	jne	.Lrun_execution_9
.Lrun_execution_13:
	movl	280(%rsp), %eax
	andl	$61440, %eax
	cmpl	$32768, %eax
	jne	.Lrun_execution_9
.Lrun_execution_14:
	jmp	.Lrun_execution_10
.Lrun_execution_15:
	testl	%ebx, %ebx
	jne	.Lrun_execution_30
.Lrun_execution_16:
	movq	$0, (%rsp)
	movq	$0, 8(%rsp)
	movq	$0, 16(%rsp)
	xorl	%ebx, %ebx
	jmp	.Lrun_execution_19
.Lrun_execution_17:
	movq	backends(%rip), %rax
	leaq	(%rbx,%rbx,2), %r12
	movl	$1, %esi
	shlq	$3, %r12
	movq	16(%rax,%r12,1), %rdi
	call	access
	testl	%eax, %eax
	jne	.Lrun_execution_31
.Lrun_execution_18:
	movq	backends(%rip), %rax
	movq	16(%rax,%r12,1), %rax
	movq	%rax, 400(%rsp)
	movq	$0, 408(%rsp)
	leaq	400(%rsp), %rdi
	call	build_command
	movq	%rax, %r12
	movq	%rsp, %rdi
	movq	%r12, %rsi
	call	list_push
	movq	%r12, %rdi
	call	free
	addq	$1, %rbx
.Lrun_execution_19:
	cmpq	backend_count(%rip), %rbx
	jb	.Lrun_execution_17
.Lrun_execution_20:
	movq	%rsp, %rsi
	movl	$2, %edi
	call	run_hyperfine
	xorl	%ebx, %ebx
	jmp	.Lrun_execution_22
.Lrun_execution_21:
	movq	(%rsp), %rax
	movq	(%rax,%rbx,8), %rdi
	call	free
	addq	$1, %rbx
.Lrun_execution_22:
	cmpq	8(%rsp), %rbx
	jb	.Lrun_execution_21
.Lrun_execution_23:
	movq	(%rsp), %rdi
	call	free
	addq	$424, %rsp
	.cfi_def_cfa_offset 40
	popq	%r14
	.cfi_restore 14
	.cfi_def_cfa_offset 32
	popq	%r13
	.cfi_restore 13
	.cfi_def_cfa_offset 24
	popq	%r12
	.cfi_restore 12
	.cfi_def_cfa_offset 16
	popq	%rbx
	.cfi_restore 3
	.cfi_def_cfa_offset 8
	ret
	.cfi_restore_state
	.cfi_remember_state
.Lrun_execution_24:
	addq	$1, %rbx
.Lrun_execution_25:
	cmpq	backend_count(%rip), %rbx
	jae	.Lrun_execution_16
.Lrun_execution_26:
	movq	backends(%rip), %rax
	leaq	(%rbx,%rbx,2), %r12
	movl	$1, %esi
	shlq	$3, %r12
	movq	16(%rax,%r12,1), %rdi
	call	access
	testl	%eax, %eax
	je	.Lrun_execution_24
.Lrun_execution_27:
	movq	backends(%rip), %rax
	movq	8(%rax,%r12,1), %rdi
	leaq	256(%rsp), %rsi
	call	stat
	testl	%eax, %eax
	jne	.Lrun_execution_32
.Lrun_execution_28:
	movl	280(%rsp), %eax
	andl	$61440, %eax
	cmpl	$32768, %eax
	jne	.Lrun_execution_32
.Lrun_execution_29:
	movq	backends(%rip), %rax
	movq	(%rax,%r12,1), %rdx
	movq	%rsp, %rdi
	xorl	%eax, %eax
	leaq	.Lstr.138(%rip), %rsi
	call	sprintf
	movq	stdout(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.11(%rip), %rsi
	movq	%rsp, %rdx
	call	fprintf
	movq	stdout(%rip), %rdi
	call	fflush
	movq	%rbx, %rdi
	call	link_backend
	jmp	.Lrun_execution_24
.Lrun_execution_30:
	movq	stdout(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.11(%rip), %rsi
	leaq	.Lstr.136(%rip), %rdx
	call	fprintf
	movq	stdout(%rip), %rdi
	call	fflush
	xorl	%ebx, %ebx
	jmp	.Lrun_execution_25
.Lrun_execution_31:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.139(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lrun_execution_32:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.137(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lrun_execution_33:
.Lrun_execution_34:
.Lrun_execution_35:
.Lrun_execution_36:
	.cfi_endproc
	.size	run_execution, .-run_execution
	.section	.text.startup,"ax",@progbits
	.p2align	4, 0x90
	.globl	main
	.type	main, @function
main:
	.cfi_startproc
.Lmain_0:
	pushq	%rbx
	.cfi_def_cfa_offset 16
	.cfi_offset 3, -16
	pushq	%rbp
	.cfi_def_cfa_offset 24
	.cfi_offset 6, -24
	pushq	%r12
	.cfi_def_cfa_offset 32
	.cfi_offset 12, -32
	pushq	%r13
	.cfi_def_cfa_offset 40
	.cfi_offset 13, -40
	pushq	%r14
	.cfi_def_cfa_offset 48
	.cfi_offset 14, -48
	pushq	%r15
	.cfi_def_cfa_offset 56
	.cfi_offset 15, -56
	subq	$1640, %rsp
	.cfi_def_cfa_offset 1696
	.cfi_remember_state
	movq	%rdi, 1616(%rsp)
	movq	%rsi, 1624(%rsp)
	leaq	linker_args(%rip), %rax
	xorl	%esi, %esi
	movl	$152, %edx
	movq	$0, (%rax)
	movq	$0, 8(%rax)
	movq	$0, 16(%rax)
	leaq	1424(%rsp), %rdi
	call	memset
	leaq	signal_handler(%rip), %rax
	movq	%rax, 1424(%rsp)
	leaq	1424(%rsp), %rdi
	addq	$8, %rdi
	call	sigemptyset
	leaq	1424(%rsp), %rsi
	movl	$2, %edi
	xorl	%edx, %edx
	call	sigaction
	leaq	1424(%rsp), %rsi
	movl	$15, %edi
	xorl	%edx, %edx
	call	sigaction
	movl	$1, %r12d
	cmpl	$1, 1616(%rsp)
	jle	.Lmain_67
.Lmain_1:
	movq	1624(%rsp), %r10
	movslq	%r12d, %rbx
	movq	(%r10,%rbx,8), %r13
	leaq	.Lstr.50(%rip), %rsi
	movq	%r13, %rdi
	call	strcmp
	testl	%eax, %eax
	jne	.Lmain_104
.Lmain_2:
	leal	1(%r12), %r10d
	movq	%r10, 1632(%rsp)
	movq	1616(%rsp), %rcx
	cmpl	%ecx, %r10d
	jge	.Lmain_148
.Lmain_3:
	movq	1624(%rsp), %r10
	movq	8(%r10,%rbx,8), %rbx
	movq	%rbx, %rdi
	call	strlen
	movq	%rax, %r12
	movl	$1, %ecx
	addq	$1, %r12
	movq	%r12, %rdi
	cmoveq	%rcx, %rdi
	call	malloc
	movq	%rax, 1584(%rsp)
	testq	%rax, %rax
	je	.Lmain_149
.Lmain_4:
	movq	%rbx, %rsi
	movq	%r12, %rdx
	movq	%rax, %rdi
	call	memcpy
	xorl	%r15d, %r15d
	movq	1584(%rsp), %r12
.Lmain_5:
	movq	%r12, %rdi
	movl	$44, %esi
	call	strchr
	movq	%rax, %rbx
	testq	%rbx, %rbx
	je	.Lmain_7
.Lmain_6:
	movb	$0, (%rbx)
.Lmain_7:
	xorl	%r13d, %r13d
	cmpb	$0, (%r12)
	je	.Lmain_103
.Lmain_8:
	jmp	.Lmain_10
.Lmain_9:
	addq	$1, %r13
	cmpq	$3, %r13
	jge	.Lmain_103
.Lmain_10:
	leaq	default_backends(%rip), %rax
	movq	%r12, %rdi
	movq	(%rax,%r13,8), %rsi
	call	strcmp
	testl	%eax, %eax
	jne	.Lmain_9
.Lmain_11:
	leaq	1(%r15), %r10
	movq	%r10, 1024(%rsp)
	testq	%rbx, %rbx
	je	.Lmain_13
.Lmain_12:
	addq	$1, %rbx
	movq	%rbx, %r12
	movq	1024(%rsp), %r15
	jmp	.Lmain_5
.Lmain_13:
	movq	1024(%rsp), %r10
	movl	$1, %ecx
	movq	%r10, %rax
	leaq	(%r10,%rax,2), %rdi
	shlq	$3, %rdi
	testq	%rdi, %rdi
	cmoveq	%rcx, %rdi
	call	malloc
	movq	%rax, 1608(%rsp)
	movq	1584(%rsp), %r14
	xorl	%ebx, %ebx
	movq	%rax, %r12
	testq	%rax, %rax
	je	.Lmain_158
.Lmain_14:
	movq	%r14, %rdi
	movl	$44, %esi
	call	strchr
	movq	%rax, %r13
	testq	%r13, %r13
	je	.Lmain_16
.Lmain_15:
	movb	$0, (%r13)
.Lmain_16:
	xorl	%ebp, %ebp
	movq	1608(%rsp), %r15
	testq	%rbx, %rbx
	je	.Lmain_19
.Lmain_17:
	movq	(%r15), %rdi
	movq	%r14, %rsi
	call	strcmp
	testl	%eax, %eax
	je	.Lmain_117
.Lmain_18:
	addq	$1, %rbp
	addq	$24, %r15
	cmpq	%rbx, %rbp
	jb	.Lmain_17
.Lmain_19:
	movq	%r14, %rdi
	call	strlen
	movq	%rax, %r15
	movl	$1, %ecx
	addq	$1, %r15
	movq	%r15, %rdi
	cmoveq	%rcx, %rdi
	call	malloc
	movq	%rax, %rbp
	testq	%rbp, %rbp
	je	.Lmain_137
.Lmain_20:
	movq	%rbp, %rdi
	movq	%r14, %rsi
	movq	%r15, %rdx
	call	memcpy
	movq	%rbp, (%r12)
	movq	$0, 8(%r12)
	movq	$0, 16(%r12)
	testq	%r13, %r13
	je	.Lmain_109
.Lmain_21:
	addq	$1, %r13
	addq	$24, %r12
	addq	$1, %rbx
	movq	%r13, %r14
	jmp	.Lmain_14
.Lmain_22:
	movq	linker_args(%rip), %rdi
	leaq	1(%rcx), %rsi
	movq	(%rdi,%rdx,8), %rdi
	addq	$1, %rdx
	movq	%rdi, (%r15,%rcx,8)
	movq	%rsi, %rcx
.Lmain_23:
	cmpq	%rax, %rdx
	jb	.Lmain_22
.Lmain_24:
	leaq	.Lstr.77(%rip), %rdx
	movq	%r15, %rdi
	movq	%rdx, (%r15,%rcx,8)
	leaq	1(%rcx), %rax
	movq	backends(%rip), %rcx
	movq	16(%rcx,%r14,1), %rcx
	movq	%rcx, (%r15,%rax,8)
	movq	$0, 8(%r15,%rax,8)
	call	build_command
	movq	%rax, %r14
	leaq	1584(%rsp), %rdi
	movq	%r14, %rsi
	call	list_push
	movq	%r14, %rdi
	call	free
	movq	%r15, %rdi
	call	free
	addq	$1, %r13
.Lmain_25:
	cmpq	backend_count(%rip), %r13
	jae	.Lmain_123
.Lmain_26:
	movq	backends(%rip), %rax
	leaq	(%r13,%r13,2), %r14
	shlq	$3, %r14
	movq	8(%rax,%r14,1), %rdi
	leaq	1280(%rsp), %rsi
	call	stat
	testl	%eax, %eax
	jne	.Lmain_150
.Lmain_27:
	movl	1304(%rsp), %eax
	andl	$61440, %eax
	cmpl	$32768, %eax
	jne	.Lmain_150
.Lmain_28:
	movq	linker_args+8(%rip), %rdi
	movl	$1, %ecx
	addq	$6, %rdi
	shlq	$3, %rdi
	testq	%rdi, %rdi
	cmoveq	%rcx, %rdi
	call	malloc
	movq	%rax, %r15
	testq	%r15, %r15
	je	.Lmain_151
.Lmain_29:
	movq	linker(%rip), %rax
	xorl	%edx, %edx
	movq	%rax, (%r15)
	movq	backends(%rip), %rax
	movq	8(%rax,%r14,1), %rax
	movq	%rax, 8(%r15)
	movq	linker_args+8(%rip), %rax
	movl	$2, %ecx
	jmp	.Lmain_23
.Lmain_30:
	movq	backends(%rip), %rax
	leaq	(%r13,%r13,2), %rcx
	movq	(%rax,%rcx,8), %rdx
	leaq	1024(%rsp), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.141(%rip), %rsi
	call	sprintf
	movq	stdout(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.11(%rip), %rsi
	leaq	1024(%rsp), %rdx
	call	fprintf
	movq	stdout(%rip), %rdi
	call	fflush
	movq	%r13, %rdi
	call	compile_backend
	addq	$1, %r13
.Lmain_31:
	cmpq	backend_count(%rip), %r13
	jb	.Lmain_30
.Lmain_32:
	addq	$1, %r12
	addq	$4, %rbx
.Lmain_33:
	movq	stage_count(%rip), %rax
	cmpq	%rax, %r12
	jae	.Lmain_118
.Lmain_34:
	cmpq	$1, %rax
	jne	.Lmain_37
.Lmain_35:
	movl	(%rbx), %eax
	testl	%eax, %eax
	jne	.Lmain_113
.Lmain_36:
	movq	stdout(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.11(%rip), %rsi
	leaq	.Lstr.140(%rip), %rdx
	call	fprintf
	movq	stdout(%rip), %rdi
	call	fflush
	xorl	%r13d, %r13d
	jmp	.Lmain_31
.Lmain_37:
	movl	(%rbx), %eax
	testl	%eax, %eax
	jne	.Lmain_115
.Lmain_38:
	movq	$0, 1584(%rsp)
	movq	$0, 1592(%rsp)
	movq	$0, 1600(%rsp)
	xorl	%r13d, %r13d
	jmp	.Lmain_40
.Lmain_39:
	movq	fearc(%rip), %rax
	movq	%rax, 1024(%rsp)
	leaq	.Lstr.125(%rip), %rax
	movq	%rax, 1032(%rsp)
	movq	backends(%rip), %rax
	leaq	(%r13,%r13,2), %rcx
	movq	(%rax,%rcx,8), %rdx
	movq	%rdx, 1040(%rsp)
	leaq	.Lstr.70(%rip), %rdx
	movq	%rdx, 1048(%rsp)
	movq	backend_opt(%rip), %rdx
	movq	%rdx, 1056(%rsp)
	leaq	.Lstr.77(%rip), %rdx
	movq	%rdx, 1064(%rsp)
	movq	8(%rax,%rcx,8), %rax
	movq	%rax, 1072(%rsp)
	movq	benchmark(%rip), %rax
	movq	%rax, 1080(%rsp)
	movq	$0, 1088(%rsp)
	leaq	1024(%rsp), %rdi
	call	build_command
	movq	%rax, %r14
	leaq	1584(%rsp), %rdi
	movq	%r14, %rsi
	call	list_push
	movq	%r14, %rdi
	call	free
	addq	$1, %r13
.Lmain_40:
	cmpq	backend_count(%rip), %r13
	jb	.Lmain_39
.Lmain_41:
	leaq	1584(%rsp), %rsi
	xorl	%edi, %edi
	call	run_hyperfine
	xorl	%r13d, %r13d
	jmp	.Lmain_43
.Lmain_42:
	movq	1584(%rsp), %rax
	movq	(%rax,%r13,8), %rdi
	call	free
	addq	$1, %r13
.Lmain_43:
	cmpq	1592(%rsp), %r13
	jb	.Lmain_42
.Lmain_44:
	movq	1584(%rsp), %rdi
	call	free
	jmp	.Lmain_32
.Lmain_45:
	movq	backends(%rip), %rax
	movq	1584(%rsp), %r10
	movq	%r10, %rdx
	leaq	(%r10,%rdx,2), %rcx
	movq	%rcx, %r10
	shlq	$3, %r10
	movq	%r10, 1024(%rsp)
	movq	(%rax,%r10,1), %rdi
	call	strlen
	movq	%rax, %r14
	movl	$1, %ecx
	movq	%r14, %rdi
	addq	$3, %rdi
	cmoveq	%rcx, %rdi
	call	malloc
	movq	%rax, %r12
	testq	%r12, %r12
	je	.Lmain_142
.Lmain_46:
	movq	%r14, %r15
	movl	$1, %ecx
	addq	$1, %r15
	movq	%r15, %rdi
	cmoveq	%rcx, %rdi
	call	malloc
	movq	%rax, %r13
	testq	%r13, %r13
	je	.Lmain_143
.Lmain_47:
	movq	backends(%rip), %rax
	movq	1024(%rsp), %r10
	movq	%r12, %rdi
	movq	%r14, %rdx
	movq	(%rax,%r10,1), %rsi
	call	memcpy
	movw	$28462, (%r12,%r14,1)
	movb	$0, 2(%r12,%r14,1)
	movq	backends(%rip), %rax
	movq	1024(%rsp), %r10
	movq	%r13, %rdi
	movq	%r15, %rdx
	movq	(%rax,%r10,1), %rsi
	call	memcpy
	movq	backends(%rip), %r10
	movq	%r10, 1608(%rsp)
	movq	artifact_dir(%rip), %r15
	movq	%r15, %rdi
	call	strlen
	movq	%rax, %rbp
	movq	%r12, %rdi
	call	strlen
	movq	%rax, %r14
	movl	$1, %ecx
	leaq	(%rbp,%r14,1), %rdi
	addq	$2, %rdi
	cmoveq	%rcx, %rdi
	call	malloc
	movq	%rax, %rbx
	testq	%rbx, %rbx
	je	.Lmain_144
.Lmain_48:
	movq	%rbx, %rdi
	movq	%r15, %rsi
	movq	%rbp, %rdx
	call	memcpy
	addq	%rbx, %rbp
	movq	%r12, %rsi
	movb	$47, (%rbp)
	addq	$1, %rbp
	addq	$1, %r14
	movq	%rbp, %rdi
	movq	%r14, %rdx
	call	memcpy
	movq	1608(%rsp), %r10
	movq	1024(%rsp), %rax
	movq	%rbx, 8(%r10,%rax,1)
	movq	backends(%rip), %r10
	movq	%r10, 1608(%rsp)
	movq	artifact_dir(%rip), %r15
	movq	%r15, %rdi
	call	strlen
	movq	%rax, %rbp
	movq	%r13, %rdi
	call	strlen
	movq	%rax, %r14
	movl	$1, %ecx
	leaq	(%rbp,%r14,1), %rdi
	addq	$2, %rdi
	cmoveq	%rcx, %rdi
	call	malloc
	movq	%rax, %rbx
	testq	%rbx, %rbx
	je	.Lmain_145
.Lmain_49:
	movq	%rbx, %rdi
	movq	%r15, %rsi
	movq	%rbp, %rdx
	call	memcpy
	addq	%rbx, %rbp
	movq	%r13, %rsi
	movb	$47, (%rbp)
	addq	$1, %rbp
	addq	$1, %r14
	movq	%rbp, %rdi
	movq	%r14, %rdx
	call	memcpy
	movq	1608(%rsp), %r10
	movq	1024(%rsp), %rax
	movq	%r12, %rdi
	movq	%rbx, 16(%r10,%rax,1)
	call	free
	movq	%r13, %rdi
	call	free
	movq	1584(%rsp), %rax
	addq	$1, %rax
	movq	%rax, 1584(%rsp)
.Lmain_50:
	movq	1584(%rsp), %r10
	cmpq	backend_count(%rip), %r10
	jb	.Lmain_45
.Lmain_51:
	movq	stdout(%rip), %rdi
	movq	benchmark(%rip), %rdx
	xorl	%eax, %eax
	leaq	.Lstr.146(%rip), %rsi
	call	fprintf
	movq	backend_opt(%rip), %rdx
	movq	%rsp, %rdi
	xorl	%eax, %eax
	leaq	.Lstr.147(%rip), %rsi
	call	sprintf
	movq	stdout(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.11(%rip), %rsi
	movq	%rsp, %rdx
	call	fprintf
	movq	stdout(%rip), %rdi
	call	fflush
	movq	$8314892193905205570, %rax
	movq	%rax, (%rsp)
	movw	$58, 8(%rsp)
	xorl	%ebx, %ebx
	jmp	.Lmain_54
.Lmain_52:
	leaq	.Lstr.150(%rip), %rdx
.Lmain_53:
	movq	backends(%rip), %rcx
	leaq	(%rbx,%rbx,2), %rsi
	movq	(%rcx,%rsi,8), %rcx
	movq	%rsp, %rdi
	leaq	.Lstr.149(%rip), %rsi
	addq	%rax, %rdi
	xorl	%eax, %eax
	call	sprintf
	addq	$1, %rbx
.Lmain_54:
	cmpq	backend_count(%rip), %rbx
	jae	.Lmain_111
.Lmain_55:
	movq	%rsp, %rdi
	call	strlen
	testq	%rbx, %rbx
	je	.Lmain_52
.Lmain_56:
	leaq	.Lstr.151(%rip), %rdx
	jmp	.Lmain_53
.Lmain_57:
	leaq	.Lstr.150(%rip), %rdx
.Lmain_58:
	leaq	stages(%rip), %rcx
	movl	(%rcx,%rbx,4), %ecx
	leaq	stage_names(%rip), %rsi
	movq	(%rsi,%rcx,8), %rcx
	movq	%rsp, %rdi
	leaq	.Lstr.149(%rip), %rsi
	addq	%rax, %rdi
	xorl	%eax, %eax
	call	sprintf
	addq	$1, %rbx
.Lmain_59:
	cmpq	stage_count(%rip), %rbx
	jae	.Lmain_112
.Lmain_60:
	movq	%rsp, %rdi
	call	strlen
	testq	%rbx, %rbx
	je	.Lmain_57
.Lmain_61:
	leaq	.Lstr.151(%rip), %rdx
	jmp	.Lmain_58
.Lmain_62:
	movq	backends(%rip), %rax
	leaq	(%rbx,%rbx,2), %rcx
	movq	(%rax,%rcx,8), %rdi
	call	free
	addq	$1, %rbx
.Lmain_63:
	cmpq	backend_count(%rip), %rbx
	jb	.Lmain_62
.Lmain_64:
	movq	backends(%rip), %rdi
	call	free
.Lmain_65:
	movq	1608(%rsp), %r10
	movq	%r10, backends(%rip)
	movq	1024(%rsp), %r10
	movq	%r10, backend_count(%rip)
	movq	1632(%rsp), %r12
.Lmain_66:
	addl	$1, %r12d
	cmpl	1616(%rsp), %r12d
	jl	.Lmain_1
.Lmain_67:
	movq	benchmark(%rip), %rdi
	testq	%rdi, %rdi
	je	.Lmain_160
.Lmain_68:
	leaq	1280(%rsp), %rsi
	call	stat
	testl	%eax, %eax
	jne	.Lmain_159
.Lmain_69:
	movl	1304(%rsp), %eax
	andl	$61440, %eax
	cmpl	$32768, %eax
	jne	.Lmain_159
.Lmain_70:
	movq	artifact_dir(%rip), %rdi
	call	mkdir_p
	movq	output_dir(%rip), %rdi
	testq	%rdi, %rdi
	je	.Lmain_72
.Lmain_71:
	call	mkdir_p
.Lmain_72:
	cmpq	$0, backends(%rip)
	je	.Lmain_124
.Lmain_73:
	xorl	%eax, %eax
	movq	%rax, 1584(%rsp)
	jmp	.Lmain_50
.Lmain_74:
	movq	linker_args(%rip), %rax
	movq	(%rax,%rbx,8), %rdi
	call	free
	addq	$1, %rbx
.Lmain_75:
	cmpq	linker_args+8(%rip), %rbx
	jb	.Lmain_74
.Lmain_76:
	movq	linker_args(%rip), %rdi
	call	free
	leaq	linker_args(%rip), %rax
	movq	$0, (%rax)
	movq	$0, 8(%rax)
	movq	$0, 16(%rax)
	xorl	%eax, %eax
	addq	$1640, %rsp
	.cfi_def_cfa_offset 56
	popq	%r15
	.cfi_restore 15
	.cfi_def_cfa_offset 48
	popq	%r14
	.cfi_restore 14
	.cfi_def_cfa_offset 40
	popq	%r13
	.cfi_restore 13
	.cfi_def_cfa_offset 32
	popq	%r12
	.cfi_restore 12
	.cfi_def_cfa_offset 24
	popq	%rbp
	.cfi_restore 6
	.cfi_def_cfa_offset 16
	popq	%rbx
	.cfi_restore 3
	.cfi_def_cfa_offset 8
	ret
	.cfi_restore_state
	.cfi_remember_state
.Lmain_77:
	leaq	stages(%rip), %rdx
	cmpl	(%rdx,%r8,4), %eax
	je	.Lmain_146
.Lmain_78:
	addq	$1, %r8
.Lmain_79:
	cmpq	%rcx, %r8
	jb	.Lmain_77
.Lmain_80:
	cmpq	$3, %rcx
	jae	.Lmain_173
.Lmain_81:
	leaq	1(%rcx), %rdx
	movq	%rdx, stage_count(%rip)
	leaq	stages(%rip), %rdx
	movl	%eax, (%rdx,%rcx,4)
	testq	%r13, %r13
	je	.Lmain_140
.Lmain_82:
	addq	$1, %r13
	movq	%r13, %r14
.Lmain_83:
	movq	%r14, %rdi
	movl	$44, %esi
	call	strchr
	movq	%rax, %r13
	testq	%r13, %r13
	je	.Lmain_85
.Lmain_84:
	movb	$0, (%r13)
.Lmain_85:
	movq	%r14, %rdi
	leaq	.Lstr.0(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	jne	.Lmain_126
.Lmain_86:
	xorl	%eax, %eax
.Lmain_87:
	movq	stage_count(%rip), %rcx
	xorl	%r8d, %r8d
	jmp	.Lmain_79
.Lmain_88:
	movq	backends(%rip), %rax
	leaq	(%rbx,%rbx,2), %rcx
	movq	(%rax,%rcx,8), %rdi
	call	free
	movq	backends(%rip), %rax
	leaq	(%rbx,%rbx,2), %rcx
	movq	8(%rax,%rcx,8), %rdi
	call	free
	movq	backends(%rip), %rax
	leaq	(%rbx,%rbx,2), %rcx
	movq	16(%rax,%rcx,8), %rdi
	call	free
	addq	$1, %rbx
.Lmain_89:
	cmpq	backend_count(%rip), %rbx
	jb	.Lmain_88
.Lmain_90:
	movq	backends(%rip), %rdi
	call	free
	jmp	.Lmain_122
.Lmain_91:
	movq	backends(%rip), %rax
	leaq	(%r13,%r13,2), %r14
	shlq	$3, %r14
	movq	8(%rax,%r14,1), %rdi
	leaq	1280(%rsp), %rsi
	call	stat
	testl	%eax, %eax
	jne	.Lmain_147
.Lmain_92:
	movl	1304(%rsp), %eax
	andl	$61440, %eax
	cmpl	$32768, %eax
	jne	.Lmain_147
.Lmain_93:
	movq	backends(%rip), %rax
	movq	(%rax,%r14,1), %rdx
	leaq	1024(%rsp), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.138(%rip), %rsi
	call	sprintf
	movq	stdout(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.11(%rip), %rsi
	leaq	1024(%rsp), %rdx
	call	fprintf
	movq	stdout(%rip), %rdi
	call	fflush
	movq	%r13, %rdi
	call	link_backend
	addq	$1, %r13
.Lmain_94:
	cmpq	backend_count(%rip), %r13
	jb	.Lmain_91
.Lmain_95:
	jmp	.Lmain_32
.Lmain_96:
	movq	1584(%rsp), %rax
	movq	(%rax,%r13,8), %rdi
	call	free
	addq	$1, %r13
.Lmain_97:
	cmpq	1592(%rsp), %r13
	jb	.Lmain_96
.Lmain_98:
	movq	1584(%rsp), %rdi
	call	free
	jmp	.Lmain_32
.Lmain_99:
	movq	backends(%rip), %r12
	leaq	default_backends(%rip), %rax
	movq	(%rax,%rbx,8), %r13
	movq	%r13, %rdi
	call	strlen
	movq	%rax, %r14
	movl	$1, %ecx
	addq	$1, %r14
	movq	%r14, %rdi
	cmoveq	%rcx, %rdi
	call	malloc
	movq	%rax, %r15
	testq	%r15, %r15
	je	.Lmain_157
.Lmain_100:
	movq	%r15, %rdi
	movq	%r13, %rsi
	movq	%r14, %rdx
	call	memcpy
	leaq	(%rbx,%rbx,2), %rax
	movq	%r15, (%r12,%rax,8)
	leaq	backends(%rip), %rax
	movq	(%rax), %rcx
	leaq	(%rbx,%rbx,2), %rdx
	movq	$0, 8(%rcx,%rdx,8)
	movq	(%rax), %rax
	leaq	(%rbx,%rbx,2), %rcx
	movq	$0, 16(%rax,%rcx,8)
	addq	$1, %rbx
.Lmain_101:
	cmpq	backend_count(%rip), %rbx
	jb	.Lmain_99
.Lmain_102:
	jmp	.Lmain_73
.Lmain_103:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.18(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_104:
	movq	%r13, %rdi
	leaq	.Lstr.51(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	je	.Lmain_2
.Lmain_105:
	movq	%r13, %rdi
	leaq	.Lstr.52(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	jne	.Lmain_131
.Lmain_106:
	addl	$1, %r12d
	cmpl	1616(%rsp), %r12d
	jge	.Lmain_177
.Lmain_107:
	movq	1624(%rsp), %r10
	movq	8(%r10,%rbx,8), %r13
	leaq	.Lstr.20(%rip), %rsi
	movq	%r13, %rdi
	call	strcmp
	testl	%eax, %eax
	jne	.Lmain_135
.Lmain_108:
	leaq	stages(%rip), %rax
	movl	$0, (%rax)
	movl	$1, 4(%rax)
	movl	$2, 8(%rax)
	movq	$3, stage_count(%rip)
	jmp	.Lmain_66
.Lmain_109:
	movq	1584(%rsp), %rdi
	call	free
	xorl	%ebx, %ebx
	cmpq	$0, backends(%rip)
	jne	.Lmain_63
.Lmain_110:
	jmp	.Lmain_65
.Lmain_111:
	movq	stdout(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.11(%rip), %rsi
	movq	%rsp, %rdx
	call	fprintf
	movq	stdout(%rip), %rdi
	call	fflush
	movq	$16452428012549203, %rax
	movq	%rax, (%rsp)
	xorl	%ebx, %ebx
	jmp	.Lmain_59
.Lmain_112:
	movq	stdout(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.11(%rip), %rsi
	movq	%rsp, %rdx
	call	fprintf
	movq	stdout(%rip), %rdi
	call	fflush
	movq	stdout(%rip), %rdi
	movq	artifact_dir(%rip), %rdx
	xorl	%eax, %eax
	leaq	.Lstr.156(%rip), %rsi
	call	fprintf
	movq	warmup(%rip), %rdx
	movq	%rsp, %rdi
	xorl	%eax, %eax
	leaq	.Lstr.157(%rip), %rsi
	call	sprintf
	movq	stdout(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.11(%rip), %rsi
	movq	%rsp, %rdx
	call	fprintf
	movq	stdout(%rip), %rdi
	call	fflush
	movq	runs(%rip), %rdx
	movq	%rsp, %rdi
	xorl	%eax, %eax
	leaq	.Lstr.158(%rip), %rsi
	call	sprintf
	movq	stdout(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.11(%rip), %rsi
	movq	%rsp, %rdx
	call	fprintf
	movq	stdout(%rip), %rdi
	call	fflush
	xorl	%r12d, %r12d
	leaq	stages(%rip), %rbx
	jmp	.Lmain_33
.Lmain_113:
	cmpl	$1, %eax
	jne	.Lmain_129
.Lmain_114:
	movq	stdout(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.11(%rip), %rsi
	leaq	.Lstr.142(%rip), %rdx
	call	fprintf
	movq	stdout(%rip), %rdi
	call	fflush
	xorl	%r13d, %r13d
	jmp	.Lmain_94
.Lmain_115:
	cmpl	$1, %eax
	jne	.Lmain_130
.Lmain_116:
	movq	$0, 1584(%rsp)
	movq	$0, 1592(%rsp)
	movq	$0, 1600(%rsp)
	xorl	%r13d, %r13d
	jmp	.Lmain_25
.Lmain_117:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.19(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_118:
	movq	output_dir(%rip), %rdx
	testq	%rdx, %rdx
	je	.Lmain_120
.Lmain_119:
	movq	stdout(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.159(%rip), %rsi
	call	fprintf
.Lmain_120:
	cmpl	$0, keep_artifacts(%rip)
	jne	.Lmain_128
.Lmain_121:
	xorl	%ebx, %ebx
	cmpq	$0, backends(%rip)
	jne	.Lmain_89
.Lmain_122:
	xorl	%ebx, %ebx
	jmp	.Lmain_75
.Lmain_123:
	leaq	1584(%rsp), %rsi
	movl	$1, %edi
	call	run_hyperfine
	xorl	%r13d, %r13d
	jmp	.Lmain_97
.Lmain_124:
	movl	$1, %eax
	movb	$0, %cl
	movl	$72, %edi
	movq	$3, backend_count(%rip)
	testb	%cl, %cl
	cmovneq	%rax, %rdi
	call	malloc
	testq	%rax, %rax
	je	.Lmain_178
.Lmain_125:
	movq	%rax, backends(%rip)
	xorl	%ebx, %ebx
	jmp	.Lmain_101
.Lmain_126:
	movq	%r14, %rdi
	leaq	.Lstr.1(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	jne	.Lmain_138
.Lmain_127:
	movl	$1, %eax
	jmp	.Lmain_87
.Lmain_128:
	movq	stdout(%rip), %rdi
	movq	artifact_dir(%rip), %rdx
	xorl	%eax, %eax
	leaq	.Lstr.160(%rip), %rsi
	call	fprintf
	jmp	.Lmain_121
.Lmain_129:
	movq	stdout(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.11(%rip), %rsi
	leaq	.Lstr.145(%rip), %rdx
	call	fprintf
	movq	stdout(%rip), %rdi
	call	fflush
	call	run_execution
	jmp	.Lmain_32
.Lmain_130:
	call	run_execution
	jmp	.Lmain_32
.Lmain_131:
	movq	%r13, %rdi
	leaq	.Lstr.53(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	je	.Lmain_106
.Lmain_132:
	movq	%r13, %rdi
	leaq	.Lstr.54(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	jne	.Lmain_152
.Lmain_133:
	movq	%r13, %rsi
	leaq	linker_args(%rip), %rdi
	call	list_push
	addl	$1, %r12d
	cmpl	1616(%rsp), %r12d
	jge	.Lmain_181
.Lmain_134:
	movq	1624(%rsp), %r10
	movq	8(%r10,%rbx,8), %rsi
	leaq	linker_args(%rip), %rdi
	call	list_push
	jmp	.Lmain_66
.Lmain_135:
	movq	%r13, %rdi
	call	strlen
	movq	%rax, %r14
	movl	$1, %ecx
	addq	$1, %r14
	movq	%r14, %rdi
	cmoveq	%rcx, %rdi
	call	malloc
	movq	%rax, %rbx
	testq	%rbx, %rbx
	je	.Lmain_179
.Lmain_136:
	movq	%rbx, %rdi
	movq	%r13, %rsi
	movq	%r14, %rdx
	call	memcpy
	movq	$0, stage_count(%rip)
	movq	%rbx, %r14
	jmp	.Lmain_83
.Lmain_137:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.14(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_138:
	movq	%r14, %rdi
	leaq	.Lstr.2(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	jne	.Lmain_180
.Lmain_139:
	movl	$2, %eax
	jmp	.Lmain_87
.Lmain_140:
	movq	%rbx, %rdi
	call	free
	cmpq	$0, stage_count(%rip)
	jne	.Lmain_66
.Lmain_141:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.27(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_142:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.14(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_143:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.14(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_144:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.14(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_145:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.14(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_146:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.25(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_147:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.137(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_148:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.49(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_149:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.14(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_150:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.132(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_151:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.14(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_152:
	movq	%r13, %rdi
	leaq	.Lstr.55(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	je	.Lmain_133
.Lmain_153:
	cmpb	$45, (%r13)
	sete	%r14b
	testb	%r14b, %r14b
	je	.Lmain_161
.Lmain_154:
	movzbl	1(%r13), %eax
	cmpb	$108, %al
	jne	.Lmain_174
.Lmain_155:
	cmpb	$0, 2(%r13)
	je	.Lmain_174
.Lmain_156:
	movq	%r13, %rsi
	leaq	linker_args(%rip), %rdi
	call	list_push
	jmp	.Lmain_66
.Lmain_157:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.14(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_158:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.14(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_159:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.98(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_160:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.96(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_161:
	movq	%r13, %rdi
	movl	$4, %edx
	leaq	.Lstr.56(%rip), %rsi
	call	strncmp
	testl	%eax, %eax
	je	.Lmain_156
.Lmain_162:
	movq	%r13, %rdi
	movl	$9, %edx
	leaq	.Lstr.57(%rip), %rsi
	call	strncmp
	testl	%eax, %eax
	je	.Lmain_156
.Lmain_163:
	movq	%r13, %rdi
	leaq	.Lstr.58(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	je	.Lmain_156
.Lmain_164:
	movq	%r13, %rdi
	leaq	.Lstr.59(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	je	.Lmain_156
.Lmain_165:
	movq	%r13, %rdi
	leaq	.Lstr.60(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	je	.Lmain_156
.Lmain_166:
	movq	%r13, %rdi
	leaq	.Lstr.61(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	je	.Lmain_156
.Lmain_167:
	movq	%r13, %rdi
	leaq	.Lstr.62(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	je	.Lmain_156
.Lmain_168:
	movq	%r13, %rdi
	leaq	.Lstr.63(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	je	.Lmain_156
.Lmain_169:
	movq	%r13, %rdi
	leaq	.Lstr.64(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	je	.Lmain_156
.Lmain_170:
	movq	%r13, %rdi
	leaq	.Lstr.65(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	jne	.Lmain_182
.Lmain_171:
	movq	%r13, %rsi
	leaq	linker_args(%rip), %rdi
	call	list_push
	addl	$1, %r12d
	cmpl	1616(%rsp), %r12d
	jl	.Lmain_188
.Lmain_172:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.49(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_173:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.26(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_174:
	cmpb	$76, %al
	jne	.Lmain_161
.Lmain_175:
	cmpb	$0, 2(%r13)
	jne	.Lmain_156
.Lmain_176:
	jmp	.Lmain_161
.Lmain_177:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.49(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_178:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.14(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_179:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.14(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_180:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.24(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_181:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.49(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_182:
	movq	%r13, %rdi
	leaq	.Lstr.66(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	je	.Lmain_171
.Lmain_183:
	movq	%r13, %rdi
	leaq	.Lstr.67(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	je	.Lmain_171
.Lmain_184:
	movq	%r13, %rdi
	leaq	.Lstr.68(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	je	.Lmain_171
.Lmain_185:
	movq	%r13, %rdi
	leaq	.Lstr.69(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	jne	.Lmain_189
.Lmain_186:
	addl	$1, %r12d
	cmpl	1616(%rsp), %r12d
	jl	.Lmain_193
.Lmain_187:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.49(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_188:
	movq	1624(%rsp), %r10
	movq	8(%r10,%rbx,8), %rsi
	leaq	linker_args(%rip), %rdi
	call	list_push
	jmp	.Lmain_66
.Lmain_189:
	movq	%r13, %rdi
	leaq	.Lstr.70(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	je	.Lmain_186
.Lmain_190:
	movq	%r13, %rdi
	leaq	.Lstr.71(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	jne	.Lmain_194
.Lmain_191:
	addl	$1, %r12d
	cmpl	1616(%rsp), %r12d
	jl	.Lmain_198
.Lmain_192:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.49(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_193:
	movq	1624(%rsp), %r10
	movq	8(%r10,%rbx,8), %rax
	movq	%rax, backend_opt(%rip)
	jmp	.Lmain_66
.Lmain_194:
	movq	%r13, %rdi
	leaq	.Lstr.72(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	je	.Lmain_191
.Lmain_195:
	movq	%r13, %rdi
	leaq	.Lstr.74(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	jne	.Lmain_208
.Lmain_196:
	addl	$1, %r12d
	cmpl	1616(%rsp), %r12d
	jl	.Lmain_212
.Lmain_197:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.49(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_198:
	movq	1624(%rsp), %r10
	movq	8(%r10,%rbx,8), %rax
	testq	%rax, %rax
	jne	.Lmain_200
.Lmain_199:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.73(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_200:
	xorl	%ecx, %ecx
	cmpb	$0, (%rax)
	je	.Lmain_199
.Lmain_201:
	movzbl	(%rax), %edx
	testb	%dl, %dl
	je	.Lmain_206
.Lmain_202:
	cmpb	$48, %dl
	jl	.Lmain_199
.Lmain_203:
	cmpb	$57, %dl
	jg	.Lmain_199
.Lmain_204:
	cmpq	$100000000, %rcx
	ja	.Lmain_199
.Lmain_205:
	leaq	(%rcx,%rcx,4), %rcx
	movsbl	%dl, %edx
	shlq	$1, %rcx
	subl	$48, %edx
	movslq	%edx, %rdx
	addq	%rdx, %rcx
	addq	$1, %rax
	jmp	.Lmain_201
.Lmain_206:
	leaq	-1(%rcx), %rax
	cmpq	$99999999, %rax
	ja	.Lmain_199
.Lmain_207:
	movq	%rcx, warmup(%rip)
	jmp	.Lmain_66
.Lmain_208:
	movq	%r13, %rdi
	leaq	.Lstr.75(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	je	.Lmain_196
.Lmain_209:
	movq	%r13, %rdi
	leaq	.Lstr.77(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	jne	.Lmain_222
.Lmain_210:
	addl	$1, %r12d
	cmpl	1616(%rsp), %r12d
	jl	.Lmain_226
.Lmain_211:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.49(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_212:
	movq	1624(%rsp), %r10
	movq	8(%r10,%rbx,8), %rax
	testq	%rax, %rax
	jne	.Lmain_214
.Lmain_213:
	movq	stderr(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.12(%rip), %rsi
	leaq	.Lstr.76(%rip), %rdx
	call	fprintf
	movl	$1, %edi
	call	exit
.Lmain_214:
	xorl	%ecx, %ecx
	cmpb	$0, (%rax)
	je	.Lmain_213
.Lmain_215:
	movzbl	(%rax), %edx
	testb	%dl, %dl
	je	.Lmain_220
.Lmain_216:
	cmpb	$48, %dl
	jl	.Lmain_213
.Lmain_217:
	cmpb	$57, %dl
	jg	.Lmain_213
.Lmain_218:
	cmpq	$100000000, %rcx
	ja	.Lmain_213
.Lmain_219:
	leaq	(%rcx,%rcx,4), %rcx
	movsbl	%dl, %edx
	shlq	$1, %rcx
	subl	$48, %edx
	movslq	%edx, %rdx
	addq	%rdx, %rcx
	addq	$1, %rax
	jmp	.Lmain_215
.Lmain_220:
	leaq	-1(%rcx), %rax
	cmpq	$99999999, %rax
	ja	.Lmain_213
.Lmain_221:
	movq	%rcx, runs(%rip)
	jmp	.Lmain_66
.Lmain_222:
	movq	%r13, %rdi
	leaq	.Lstr.78(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	je	.Lmain_210
.Lmain_223:
	movq	%r13, %rdi
	leaq	.Lstr.79(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	jne	.Lmain_228
.Lmain_224:
	addl	$1, %r12d
	cmpl	1616(%rsp), %r12d
	jl	.Lmain_227
.Lmain_225:
	leaq	.Lstr.49(%rip), %rdi
	call	die
.Lmain_226:
	movq	1624(%rsp), %r10
	movq	8(%r10,%rbx,8), %rax
	movq	%rax, output_dir(%rip)
	jmp	.Lmain_66
.Lmain_227:
	movq	1624(%rsp), %r10
	movq	8(%r10,%rbx,8), %rax
	movq	%rax, artifact_dir(%rip)
	jmp	.Lmain_66
.Lmain_228:
	movq	%r13, %rdi
	leaq	.Lstr.80(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	jne	.Lmain_232
.Lmain_229:
	addl	$1, %r12d
	cmpl	1616(%rsp), %r12d
	jl	.Lmain_231
.Lmain_230:
	leaq	.Lstr.49(%rip), %rdi
	call	die
.Lmain_231:
	movq	1624(%rsp), %r10
	movq	8(%r10,%rbx,8), %rax
	movq	%rax, linker(%rip)
	jmp	.Lmain_66
.Lmain_232:
	movq	%r13, %rdi
	leaq	.Lstr.81(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	jne	.Lmain_236
.Lmain_233:
	addl	$1, %r12d
	cmpl	1616(%rsp), %r12d
	jl	.Lmain_235
.Lmain_234:
	leaq	.Lstr.49(%rip), %rdi
	call	die
.Lmain_235:
	movq	1624(%rsp), %r10
	movq	8(%r10,%rbx,8), %rsi
	leaq	linker_args(%rip), %rdi
	call	list_push
	jmp	.Lmain_66
.Lmain_236:
	movq	%r13, %rdi
	leaq	.Lstr.82(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	jne	.Lmain_240
.Lmain_237:
	addl	$1, %r12d
	cmpl	1616(%rsp), %r12d
	jl	.Lmain_239
.Lmain_238:
	leaq	.Lstr.49(%rip), %rdi
	call	die
.Lmain_239:
	movq	1624(%rsp), %r10
	movq	8(%r10,%rbx,8), %rax
	movq	%rax, fearc(%rip)
	jmp	.Lmain_66
.Lmain_240:
	movq	%r13, %rdi
	leaq	.Lstr.83(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	jne	.Lmain_244
.Lmain_241:
	addl	$1, %r12d
	cmpl	1616(%rsp), %r12d
	jl	.Lmain_243
.Lmain_242:
	leaq	.Lstr.49(%rip), %rdi
	call	die
.Lmain_243:
	movq	1624(%rsp), %r10
	movq	8(%r10,%rbx,8), %rax
	movq	%rax, hyperfine(%rip)
	jmp	.Lmain_66
.Lmain_244:
	movq	%r13, %rdi
	leaq	.Lstr.84(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	jne	.Lmain_246
.Lmain_245:
	movl	$1, keep_artifacts(%rip)
	jmp	.Lmain_66
.Lmain_246:
	movq	%r13, %rdi
	leaq	.Lstr.85(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	jne	.Lmain_248
.Lmain_247:
	movl	$1, show_output(%rip)
	jmp	.Lmain_66
.Lmain_248:
	movq	%r13, %rdi
	leaq	.Lstr.86(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	jne	.Lmain_250
.Lmain_249:
	leaq	.Lstr.28(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.29(%rip), %rsi
	call	printf
	leaq	.Lfold.0(%rip), %rdi
	call	puts
	leaq	.Lfold.1(%rip), %rdi
	call	puts
	leaq	.Lfold.2(%rip), %rdi
	call	puts
	leaq	.Lfold.3(%rip), %rdi
	call	puts
	leaq	.Lfold.4(%rip), %rdi
	call	puts
	leaq	.Lfold.5(%rip), %rdi
	call	puts
	leaq	.Lfold.6(%rip), %rdi
	call	puts
	leaq	.Lfold.7(%rip), %rdi
	call	puts
	leaq	.Lfold.8(%rip), %rdi
	call	puts
	leaq	.Lfold.9(%rip), %rdi
	call	puts
	leaq	.Lfold.10(%rip), %rdi
	call	puts
	leaq	.Lfold.11(%rip), %rdi
	call	puts
	leaq	.Lfold.12(%rip), %rdi
	call	puts
	leaq	.Lfold.13(%rip), %rdi
	call	puts
	leaq	.Lfold.14(%rip), %rdi
	call	puts
	leaq	.Lfold.15(%rip), %rdi
	call	puts
	leaq	.Lfold.16(%rip), %rdi
	call	puts
	leaq	.Lfold.17(%rip), %rdi
	call	puts
	leaq	.Lfold.18(%rip), %rdi
	call	puts
	xorl	%edi, %edi
	call	exit
.Lmain_250:
	movq	%r13, %rdi
	leaq	.Lstr.87(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	je	.Lmain_249
.Lmain_251:
	movq	%r13, %rdi
	leaq	.Lstr.88(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	jne	.Lmain_253
.Lmain_252:
	leaq	.Lstr.90(%rip), %rdi
	xorl	%eax, %eax
	leaq	.Lstr.29(%rip), %rsi
	call	printf
	xorl	%edi, %edi
	call	exit
.Lmain_253:
	movq	%r13, %rdi
	leaq	.Lstr.89(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	je	.Lmain_252
.Lmain_254:
	movq	%r13, %rdi
	leaq	.Lstr.92(%rip), %rsi
	call	strcmp
	testl	%eax, %eax
	jne	.Lmain_260
.Lmain_255:
	addl	$1, %r12d
	cmpl	1616(%rsp), %r12d
	jge	.Lmain_258
.Lmain_256:
	cmpq	$0, benchmark(%rip)
	jne	.Lmain_258
.Lmain_257:
	movq	1624(%rsp), %r10
	addl	$1, %r12d
	movq	8(%r10,%rbx,8), %rax
	movq	%rax, benchmark(%rip)
.Lmain_258:
	cmpl	1616(%rsp), %r12d
	jge	.Lmain_67
.Lmain_259:
	leaq	.Lstr.93(%rip), %rdi
	call	die
.Lmain_260:
	testb	%r14b, %r14b
	je	.Lmain_262
.Lmain_261:
	leaq	.Lstr.94(%rip), %rdi
	call	die
.Lmain_262:
	cmpq	$0, benchmark(%rip)
	jne	.Lmain_264
.Lmain_263:
	movq	%r13, benchmark(%rip)
	jmp	.Lmain_66
.Lmain_264:
	leaq	.Lstr.93(%rip), %rdi
	call	die
.Lmain_265:
.Lmain_266:
.Lmain_267:
.Lmain_268:
.Lmain_269:
.Lmain_270:
.Lmain_271:
.Lmain_272:
.Lmain_273:
.Lmain_274:
.Lmain_275:
.Lmain_276:
.Lmain_277:
.Lmain_278:
.Lmain_279:
.Lmain_280:
.Lmain_281:
.Lmain_282:
.Lmain_283:
.Lmain_284:
.Lmain_285:
.Lmain_286:
.Lmain_287:
.Lmain_288:
.Lmain_289:
.Lmain_290:
.Lmain_291:
.Lmain_292:
.Lmain_293:
.Lmain_294:
.Lmain_295:
.Lmain_296:
.Lmain_297:
.Lmain_298:
.Lmain_299:
.Lmain_300:
.Lmain_301:
.Lmain_302:
.Lmain_303:
.Lmain_304:
.Lmain_305:
.Lmain_306:
.Lmain_307:
.Lmain_308:
.Lmain_309:
.Lmain_310:
.Lmain_311:
.Lmain_312:
.Lmain_313:
.Lmain_314:
	.cfi_endproc
	.size	main, .-main
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lstr.160, @object
.Lstr.160:
	.ascii	"fear-bench: Artifacts are stored in: %s\012\000"
	.size	.Lstr.160, .-.Lstr.160
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lstr.159, @object
.Lstr.159:
	.ascii	"fear-bench: Results saved to: %s\012\000"
	.size	.Lstr.159, .-.Lstr.159
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.158, @object
.Lstr.158:
	.ascii	"Runs: %lu\000"
	.size	.Lstr.158, .-.Lstr.158
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.157, @object
.Lstr.157:
	.ascii	"Warmup: %lu\000"
	.size	.Lstr.157, .-.Lstr.157
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lstr.156, @object
.Lstr.156:
	.ascii	"fear-bench: Artifact directory: %s\012\000"
	.size	.Lstr.156, .-.Lstr.156
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.151, @object
.Lstr.151:
	.ascii	", \000"
	.size	.Lstr.151, .-.Lstr.151
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.150, @object
.Lstr.150:
	.ascii	" \000"
	.size	.Lstr.150, .-.Lstr.150
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.149, @object
.Lstr.149:
	.ascii	"%s%s\000"
	.size	.Lstr.149, .-.Lstr.149
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.147, @object
.Lstr.147:
	.ascii	"Backend optimization: %s\000"
	.size	.Lstr.147, .-.Lstr.147
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.146, @object
.Lstr.146:
	.ascii	"fear-bench: Benchmark: %s\012\000"
	.size	.Lstr.146, .-.Lstr.146
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.145, @object
.Lstr.145:
	.ascii	"Running execution\000"
	.size	.Lstr.145, .-.Lstr.145
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lstr.142, @object
.Lstr.142:
	.ascii	"Running linking once (without hyperfine)\000"
	.size	.Lstr.142, .-.Lstr.142
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.141, @object
.Lstr.141:
	.ascii	"Compiling with %s\000"
	.size	.Lstr.141, .-.Lstr.141
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lstr.140, @object
.Lstr.140:
	.ascii	"Running compilation once (without hyperfine)\000"
	.size	.Lstr.140, .-.Lstr.140
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lstr.139, @object
.Lstr.139:
	.ascii	"executable not found or not executable\000"
	.size	.Lstr.139, .-.Lstr.139
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.138, @object
.Lstr.138:
	.ascii	"Linking %s\000"
	.size	.Lstr.138, .-.Lstr.138
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.137, @object
.Lstr.137:
	.ascii	"object file not found\000"
	.size	.Lstr.137, .-.Lstr.137
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.136, @object
.Lstr.136:
	.ascii	"Preparing missing executables\000"
	.size	.Lstr.136, .-.Lstr.136
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.135, @object
.Lstr.135:
	.ascii	"Compiling %s\000"
	.size	.Lstr.135, .-.Lstr.135
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lstr.134, @object
.Lstr.134:
	.ascii	"Preparing missing object files\000"
	.size	.Lstr.134, .-.Lstr.134
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lstr.132, @object
.Lstr.132:
	.ascii	"object file not found; run compilation first\000"
	.size	.Lstr.132, .-.Lstr.132
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.125, @object
.Lstr.125:
	.ascii	"--backend\000"
	.size	.Lstr.125, .-.Lstr.125
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lstr.124, @object
.Lstr.124:
	.ascii	"fear-bench: hyperfine failed (status %d)\012\000"
	.size	.Lstr.124, .-.Lstr.124
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.123, @object
.Lstr.123:
	.ascii	"Benchmarking %s\000"
	.size	.Lstr.123, .-.Lstr.123
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.121, @object
.Lstr.121:
	.ascii	"--export-json\000"
	.size	.Lstr.121, .-.Lstr.121
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.120, @object
.Lstr.120:
	.ascii	"%s.json\000"
	.size	.Lstr.120, .-.Lstr.120
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.116, @object
.Lstr.116:
	.ascii	"%lu\000"
	.size	.Lstr.116, .-.Lstr.116
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.115, @object
.Lstr.115:
	.ascii	"-c\000"
	.size	.Lstr.115, .-.Lstr.115
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.114, @object
.Lstr.114:
	.ascii	"/bin/sh\000"
	.size	.Lstr.114, .-.Lstr.114
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lstr.113, @object
.Lstr.113:
	.ascii	"Hyperfine not found; running each command once\000"
	.size	.Lstr.113, .-.Lstr.113
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.112, @object
.Lstr.112:
	.ascii	"no commands to benchmark\000"
	.size	.Lstr.112, .-.Lstr.112
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.108, @object
.Lstr.108:
	.ascii	"w\000"
	.size	.Lstr.108, .-.Lstr.108
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.107, @object
.Lstr.107:
	.ascii	"/dev/null\000"
	.size	.Lstr.107, .-.Lstr.107
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lstr.102, @object
.Lstr.102:
	.ascii	"fear-bench: command failed (status %d): %s\012\000"
	.size	.Lstr.102, .-.Lstr.102
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.101, @object
.Lstr.101:
	.ascii	"waitpid failed\000"
	.size	.Lstr.101, .-.Lstr.101
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lstr.100, @object
.Lstr.100:
	.ascii	"fear-bench: cannot execute %s: %s\012\000"
	.size	.Lstr.100, .-.Lstr.100
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.99, @object
.Lstr.99:
	.ascii	"fork failed\000"
	.size	.Lstr.99, .-.Lstr.99
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.98, @object
.Lstr.98:
	.ascii	"benchmark file not found\000"
	.size	.Lstr.98, .-.Lstr.98
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.96, @object
.Lstr.96:
	.ascii	"missing benchmark file\000"
	.size	.Lstr.96, .-.Lstr.96
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.94, @object
.Lstr.94:
	.ascii	"unknown option\000"
	.size	.Lstr.94, .-.Lstr.94
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.93, @object
.Lstr.93:
	.ascii	"unexpected argument\000"
	.size	.Lstr.93, .-.Lstr.93
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.92, @object
.Lstr.92:
	.ascii	"--\000"
	.size	.Lstr.92, .-.Lstr.92
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.90, @object
.Lstr.90:
	.ascii	"fear-bench %s\012\000"
	.size	.Lstr.90, .-.Lstr.90
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.89, @object
.Lstr.89:
	.ascii	"--version\000"
	.size	.Lstr.89, .-.Lstr.89
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.88, @object
.Lstr.88:
	.ascii	"-V\000"
	.size	.Lstr.88, .-.Lstr.88
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.87, @object
.Lstr.87:
	.ascii	"--help\000"
	.size	.Lstr.87, .-.Lstr.87
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.86, @object
.Lstr.86:
	.ascii	"-h\000"
	.size	.Lstr.86, .-.Lstr.86
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.85, @object
.Lstr.85:
	.ascii	"--show-output\000"
	.size	.Lstr.85, .-.Lstr.85
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.84, @object
.Lstr.84:
	.ascii	"--keep-artifacts\000"
	.size	.Lstr.84, .-.Lstr.84
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.83, @object
.Lstr.83:
	.ascii	"--hyperfine\000"
	.size	.Lstr.83, .-.Lstr.83
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.82, @object
.Lstr.82:
	.ascii	"--fearc\000"
	.size	.Lstr.82, .-.Lstr.82
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.81, @object
.Lstr.81:
	.ascii	"--linker-arg\000"
	.size	.Lstr.81, .-.Lstr.81
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.80, @object
.Lstr.80:
	.ascii	"--linker\000"
	.size	.Lstr.80, .-.Lstr.80
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.79, @object
.Lstr.79:
	.ascii	"--artifact-dir\000"
	.size	.Lstr.79, .-.Lstr.79
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.78, @object
.Lstr.78:
	.ascii	"--output\000"
	.size	.Lstr.78, .-.Lstr.78
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.77, @object
.Lstr.77:
	.ascii	"-o\000"
	.size	.Lstr.77, .-.Lstr.77
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lstr.76, @object
.Lstr.76:
	.ascii	"runs must be a positive integer\000"
	.size	.Lstr.76, .-.Lstr.76
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.75, @object
.Lstr.75:
	.ascii	"--runs\000"
	.size	.Lstr.75, .-.Lstr.75
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.74, @object
.Lstr.74:
	.ascii	"-r\000"
	.size	.Lstr.74, .-.Lstr.74
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lstr.73, @object
.Lstr.73:
	.ascii	"warmup must be a positive integer\000"
	.size	.Lstr.73, .-.Lstr.73
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.72, @object
.Lstr.72:
	.ascii	"--warmup\000"
	.size	.Lstr.72, .-.Lstr.72
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.71, @object
.Lstr.71:
	.ascii	"-w\000"
	.size	.Lstr.71, .-.Lstr.71
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.70, @object
.Lstr.70:
	.ascii	"--backend-opt\000"
	.size	.Lstr.70, .-.Lstr.70
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.69, @object
.Lstr.69:
	.ascii	"-O\000"
	.size	.Lstr.69, .-.Lstr.69
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.68, @object
.Lstr.68:
	.ascii	"-z\000"
	.size	.Lstr.68, .-.Lstr.68
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.67, @object
.Lstr.67:
	.ascii	"-T\000"
	.size	.Lstr.67, .-.Lstr.67
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.66, @object
.Lstr.66:
	.ascii	"-u\000"
	.size	.Lstr.66, .-.Lstr.66
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.65, @object
.Lstr.65:
	.ascii	"-Xlinker\000"
	.size	.Lstr.65, .-.Lstr.65
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.64, @object
.Lstr.64:
	.ascii	"-v\000"
	.size	.Lstr.64, .-.Lstr.64
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.63, @object
.Lstr.63:
	.ascii	"-no-pie\000"
	.size	.Lstr.63, .-.Lstr.63
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.62, @object
.Lstr.62:
	.ascii	"-pie\000"
	.size	.Lstr.62, .-.Lstr.62
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.61, @object
.Lstr.61:
	.ascii	"-rdynamic\000"
	.size	.Lstr.61, .-.Lstr.61
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.60, @object
.Lstr.60:
	.ascii	"-shared\000"
	.size	.Lstr.60, .-.Lstr.60
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.59, @object
.Lstr.59:
	.ascii	"-static\000"
	.size	.Lstr.59, .-.Lstr.59
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.58, @object
.Lstr.58:
	.ascii	"-pthread\000"
	.size	.Lstr.58, .-.Lstr.58
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.57, @object
.Lstr.57:
	.ascii	"-fuse-ld=\000"
	.size	.Lstr.57, .-.Lstr.57
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.56, @object
.Lstr.56:
	.ascii	"-Wl,\000"
	.size	.Lstr.56, .-.Lstr.56
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.55, @object
.Lstr.55:
	.ascii	"-L\000"
	.size	.Lstr.55, .-.Lstr.55
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.54, @object
.Lstr.54:
	.ascii	"-l\000"
	.size	.Lstr.54, .-.Lstr.54
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.53, @object
.Lstr.53:
	.ascii	"--stages\000"
	.size	.Lstr.53, .-.Lstr.53
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.52, @object
.Lstr.52:
	.ascii	"-s\000"
	.size	.Lstr.52, .-.Lstr.52
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.51, @object
.Lstr.51:
	.ascii	"--backends\000"
	.size	.Lstr.51, .-.Lstr.51
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.50, @object
.Lstr.50:
	.ascii	"-b\000"
	.size	.Lstr.50, .-.Lstr.50
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.49, @object
.Lstr.49:
	.ascii	"missing option argument\000"
	.size	.Lstr.49, .-.Lstr.49
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.29, @object
.Lstr.29:
	.ascii	"0.1.0\000"
	.size	.Lstr.29, .-.Lstr.29
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.28, @object
.Lstr.28:
	.ascii	"fear-bench %s\012\012\000"
	.size	.Lstr.28, .-.Lstr.28
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.27, @object
.Lstr.27:
	.ascii	"no stages specified\000"
	.size	.Lstr.27, .-.Lstr.27
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.26, @object
.Lstr.26:
	.ascii	"too many stages\000"
	.size	.Lstr.26, .-.Lstr.26
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.25, @object
.Lstr.25:
	.ascii	"duplicate stage\000"
	.size	.Lstr.25, .-.Lstr.25
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.24, @object
.Lstr.24:
	.ascii	"unsupported stage\000"
	.size	.Lstr.24, .-.Lstr.24
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.20, @object
.Lstr.20:
	.ascii	"all\000"
	.size	.Lstr.20, .-.Lstr.20
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.19, @object
.Lstr.19:
	.ascii	"duplicate backend\000"
	.size	.Lstr.19, .-.Lstr.19
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lstr.18, @object
.Lstr.18:
	.ascii	"invalid or unsupported backend\000"
	.size	.Lstr.18, .-.Lstr.18
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.17, @object
.Lstr.17:
	.ascii	"cannot create directory\000"
	.size	.Lstr.17, .-.Lstr.17
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.16, @object
.Lstr.16:
	.ascii	"empty directory path\000"
	.size	.Lstr.16, .-.Lstr.16
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.14, @object
.Lstr.14:
	.ascii	"out of memory\000"
	.size	.Lstr.14, .-.Lstr.14
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.13, @object
.Lstr.13:
	.ascii	"fear-bench: error: %s: %s\012\000"
	.size	.Lstr.13, .-.Lstr.13
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.12, @object
.Lstr.12:
	.ascii	"fear-bench: error: %s\012\000"
	.size	.Lstr.12, .-.Lstr.12
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.11, @object
.Lstr.11:
	.ascii	"fear-bench: %s\012\000"
	.size	.Lstr.11, .-.Lstr.11
	.data
	.p2align	2
	.type	interrupted, @object
interrupted:
	.long	0
	.size	interrupted, .-interrupted
	.data
	.p2align	2
	.type	hyperfine_available, @object
hyperfine_available:
	.long	0
	.size	hyperfine_available, .-hyperfine_available
	.data
	.p2align	2
	.type	hyperfine_checked, @object
hyperfine_checked:
	.long	0
	.size	hyperfine_checked, .-hyperfine_checked
	.data
	.p2align	2
	.type	show_output, @object
show_output:
	.long	0
	.size	show_output, .-show_output
	.data
	.p2align	2
	.type	keep_artifacts, @object
keep_artifacts:
	.long	0
	.size	keep_artifacts, .-keep_artifacts
	.data
	.p2align	3
	.type	runs, @object
runs:
	.quad	10
	.size	runs, .-runs
	.data
	.p2align	3
	.type	warmup, @object
warmup:
	.quad	3
	.size	warmup, .-warmup
	.data
	.p2align	3
	.type	artifact_dir, @object
artifact_dir:
	.quad	.Lstr.10
	.size	artifact_dir, .-artifact_dir
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.10, @object
.Lstr.10:
	.ascii	"/tmp\000"
	.size	.Lstr.10, .-.Lstr.10
	.data
	.p2align	3
	.type	output_dir, @object
output_dir:
	.quad	0
	.size	output_dir, .-output_dir
	.data
	.p2align	3
	.type	backend_opt, @object
backend_opt:
	.quad	.Lstr.9
	.size	backend_opt, .-backend_opt
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.9, @object
.Lstr.9:
	.ascii	"aggressive\000"
	.size	.Lstr.9, .-.Lstr.9
	.data
	.p2align	3
	.type	benchmark, @object
benchmark:
	.quad	0
	.size	benchmark, .-benchmark
	.data
	.p2align	3
	.type	linker, @object
linker:
	.quad	.Lstr.8
	.size	linker, .-linker
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.8, @object
.Lstr.8:
	.ascii	"cc\000"
	.size	.Lstr.8, .-.Lstr.8
	.data
	.p2align	3
	.type	hyperfine, @object
hyperfine:
	.quad	.Lstr.7
	.size	hyperfine, .-hyperfine
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.7, @object
.Lstr.7:
	.ascii	"hyperfine\000"
	.size	.Lstr.7, .-.Lstr.7
	.data
	.p2align	3
	.type	fearc, @object
fearc:
	.quad	.Lstr.6
	.size	fearc, .-fearc
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.6, @object
.Lstr.6:
	.ascii	"fearc\000"
	.size	.Lstr.6, .-.Lstr.6
	.bss
	.p2align	4
	.type	linker_args, @object
linker_args:
	.space	24
	.size	linker_args, .-linker_args
	.data
	.p2align	3
	.type	stage_count, @object
stage_count:
	.quad	1
	.size	stage_count, .-stage_count
	.data
	.p2align	3
	.type	stages, @object
stages:
	.long	2
	.space	8
	.size	stages, .-stages
	.data
	.p2align	3
	.type	backend_count, @object
backend_count:
	.quad	0
	.size	backend_count, .-backend_count
	.data
	.p2align	3
	.type	backends, @object
backends:
	.quad	0
	.size	backends, .-backends
	.section	.data.rel.ro.local,"aw",@progbits
	.p2align	4
	.type	default_backends, @object
default_backends:
	.quad	.Lstr.3
	.quad	.Lstr.4
	.quad	.Lstr.5
	.size	default_backends, .-default_backends
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.5, @object
.Lstr.5:
	.ascii	"forge\000"
	.size	.Lstr.5, .-.Lstr.5
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.4, @object
.Lstr.4:
	.ascii	"llvm\000"
	.size	.Lstr.4, .-.Lstr.4
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.3, @object
.Lstr.3:
	.ascii	"cranelift\000"
	.size	.Lstr.3, .-.Lstr.3
	.section	.data.rel.ro.local,"aw",@progbits
	.p2align	4
	.type	stage_names, @object
stage_names:
	.quad	.Lstr.0
	.quad	.Lstr.1
	.quad	.Lstr.2
	.size	stage_names, .-stage_names
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.2, @object
.Lstr.2:
	.ascii	"execution\000"
	.size	.Lstr.2, .-.Lstr.2
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.1, @object
.Lstr.1:
	.ascii	"linking\000"
	.size	.Lstr.1, .-.Lstr.1
	.section	.rodata.str1.1,"aMS",@progbits,1
	.p2align	0
	.type	.Lstr.0, @object
.Lstr.0:
	.ascii	"compilation\000"
	.size	.Lstr.0, .-.Lstr.0
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lfold.0, @object
.Lfold.0:
	.ascii	"Usage: fear-bench [OPTIONS] <benchmark>\012\000"
	.size	.Lfold.0, .-.Lfold.0
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lfold.1, @object
.Lfold.1:
	.ascii	"  -b, --backends LIST       cranelift,llvm,forge\000"
	.size	.Lfold.1, .-.Lfold.1
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lfold.2, @object
.Lfold.2:
	.ascii	"  -s, --stages LIST         compilation,linking,execution or all (default: execution)\000"
	.size	.Lfold.2, .-.Lfold.2
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lfold.3, @object
.Lfold.3:
	.ascii	"  -lLIB, -LPATH             Link libraries and add library search paths\000"
	.size	.Lfold.3, .-.Lfold.3
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lfold.4, @object
.Lfold.4:
	.ascii	"  -l LIB, -L PATH           Separated forms of -l and -L\000"
	.size	.Lfold.4, .-.Lfold.4
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lfold.5, @object
.Lfold.5:
	.ascii	"      -Wl,OPTIONS           Pass options to the linker\000"
	.size	.Lfold.5, .-.Lfold.5
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lfold.6, @object
.Lfold.6:
	.ascii	"  -O, --backend-opt LEVEL   Backend optimization level\000"
	.size	.Lfold.6, .-.Lfold.6
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lfold.7, @object
.Lfold.7:
	.ascii	"  -w, --warmup COUNT        Hyperfine warmup count\000"
	.size	.Lfold.7, .-.Lfold.7
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lfold.8, @object
.Lfold.8:
	.ascii	"  -r, --runs COUNT          Hyperfine run count\000"
	.size	.Lfold.8, .-.Lfold.8
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lfold.9, @object
.Lfold.9:
	.ascii	"  -o, --output DIR          Results directory\000"
	.size	.Lfold.9, .-.Lfold.9
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lfold.10, @object
.Lfold.10:
	.ascii	"      --artifact-dir DIR    Artifact directory\000"
	.size	.Lfold.10, .-.Lfold.10
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lfold.11, @object
.Lfold.11:
	.ascii	"      --linker PATH         Linker command\000"
	.size	.Lfold.11, .-.Lfold.11
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lfold.12, @object
.Lfold.12:
	.ascii	"      --linker-arg ARG      Pass an arbitrary linker argument\000"
	.size	.Lfold.12, .-.Lfold.12
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lfold.13, @object
.Lfold.13:
	.ascii	"      --keep-artifacts      Keep generated artifacts\000"
	.size	.Lfold.13, .-.Lfold.13
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lfold.14, @object
.Lfold.14:
	.ascii	"      --show-output         Show benchmark output\000"
	.size	.Lfold.14, .-.Lfold.14
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lfold.15, @object
.Lfold.15:
	.ascii	"      --fearc PATH          fearc executable\000"
	.size	.Lfold.15, .-.Lfold.15
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lfold.16, @object
.Lfold.16:
	.ascii	"      --hyperfine PATH      hyperfine executable\000"
	.size	.Lfold.16, .-.Lfold.16
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lfold.17, @object
.Lfold.17:
	.ascii	"  -h, --help                Show help\000"
	.size	.Lfold.17, .-.Lfold.17
	.section	.rodata.str1.8,"aMS",@progbits,1
	.p2align	3
	.type	.Lfold.18, @object
.Lfold.18:
	.ascii	"  -V, --version             Show version\000"
	.size	.Lfold.18, .-.Lfold.18
	.ident	"rucc 0.30.15"
	.section	.note.GNU-stack,"",@progbits
